//! J1-A isolated local admission prototype. No Agent registration or wire API.
//! Only a trusted local fixture owns the session and may issue/revoke grants.
//! The synchronous sampler is not interruptible: budget/cancel checks suppress
//! late results after return, not a hard execution deadline.
use super::{LinuxSummarySampler, SystemSummary, scope_recovery::kernel::custody::CustodyFence};
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, Visitor},
};
use std::{
    io::{self, Write},
    num::NonZeroU64,
    sync::{
        Arc, Mutex, MutexGuard, TryLockError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

pub const CAPABILITY: &str = "operlith.system.get_metrics";
pub const CAPABILITY_VERSION: u32 = 1;
pub const RESOURCE: &str = "local:system-summary";
pub const MAX_REQUEST_BYTES: usize = 8 * 1024;
pub const MAX_RESULT_BYTES: usize = 64 * 1024;
pub const MAX_INVOCATION_TIME: Duration = Duration::from_secs(5);
const MAX_GRANT_TIME: Duration = Duration::from_secs(60);

mod custodied;
pub use custodied::CustodiedFixturePermit;
mod fixture_child;
mod worker_result;
use fixture_child::{Outcome, Owner, StopReason};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvocationError {
    InvalidGrantLifetime,
    Denied,
    GrantExpired,
    InvalidRequest,
    InputLimit,
    Busy,
    CancelledBeforeStart,
    CancelledAfterReturn,
    DeadlineBeforeStart,
    DeadlineAfterReturn,
    CancelledInFlight,
    DeadlineInFlight,
    InvalidWorkerResult,
    WorkerFailed,
    WorkerStderr,
    WorkerIo,
    ChildUnreclaimed,
    ChildScopeUnconfirmed,
    ChildMembershipUnconfirmed,
    CustodyUnavailable,
    OutputLimit,
    SerializationFailed,
    StateUnavailable,
}

/// Local cleanup observation, never a capability result or tree-reclaimed
/// proof. None does not prove there was no child or outstanding resource.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RetainedChildReap {
    NoRetainedOwner,
    Pending,
    Reaped,
}

/// A trusted local caller's one-way cancellation request. It is not proof
/// that the operating system has stopped an in-flight source read.
#[derive(Default)]
pub struct Cancellation {
    requested: AtomicBool,
}

impl Cancellation {
    pub fn cancel(&self) {
        self.requested.store(true, Ordering::Release);
    }

    fn requested(&self) -> bool {
        self.requested.load(Ordering::Acquire)
    }
}

/// Opaque in-process identity; not serializable, not supplied in request JSON.
pub struct LocalGrant {
    identity: Arc<()>,
}

struct Lease {
    identity: Arc<()>,
    expires: Instant,
}

struct EmptyParams;

impl<'de> Deserialize<'de> for EmptyParams {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct EmptyObject;
        impl<'de> Visitor<'de> for EmptyObject {
            type Value = EmptyParams;
            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("an empty JSON object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                if map.next_key::<de::IgnoredAny>()?.is_some() {
                    return Err(de::Error::custom("summary parameters must be empty"));
                }
                Ok(EmptyParams)
            }
        }
        deserializer.deserialize_map(EmptyObject)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    capability: String,
    version: u32,
    resource: String,
    resource_generation: u64,
    #[serde(rename = "params")]
    _params: EmptyParams,
}

fn parse_request(bytes: &[u8], generation: NonZeroU64) -> Result<(), InvocationError> {
    if bytes.len() > MAX_REQUEST_BYTES {
        return Err(InvocationError::InputLimit);
    }
    // Serde's derived struct visitor also accepts positional sequences.
    // The prototype request contract admits JSON objects only.
    if bytes.iter().find(|byte| !byte.is_ascii_whitespace()) != Some(&b'{') {
        return Err(InvocationError::InvalidRequest);
    }
    let request: Request =
        serde_json::from_slice(bytes).map_err(|_| InvocationError::InvalidRequest)?;
    if request.capability != CAPABILITY
        || request.version != CAPABILITY_VERSION
        || request.resource != RESOURCE
        || request.resource_generation != generation.get()
    {
        return Err(InvocationError::Denied);
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum Checkpoint {
    Before,
    InFlight,
    After,
}

fn lock_available<T>(mutex: &Mutex<T>) -> Result<MutexGuard<'_, T>, InvocationError> {
    mutex.try_lock().map_err(|error| match error {
        TryLockError::WouldBlock => InvocationError::Busy,
        TryLockError::Poisoned(_) => InvocationError::StateUnavailable,
    })
}

/// Fixed resource, one active call, no queue. Replacing the local grant
/// requires exclusive ownership and resets the CPU baseline. There is no
/// background sampler, cache, normal user storage, or remote connection.
pub struct LocalSummarySession {
    generation: NonZeroU64,
    lease: Mutex<Option<Lease>>,
    sampler: Mutex<LinuxSummarySampler>,
    disabled: AtomicBool,
    unreclaimed: Mutex<Option<Owner>>,
}

impl LocalSummarySession {
    pub fn new(generation: NonZeroU64) -> Self {
        Self {
            generation,
            lease: Mutex::new(None),
            sampler: Mutex::new(LinuxSummarySampler::default()),
            disabled: AtomicBool::new(false),
            unreclaimed: Mutex::new(None),
        }
    }

    /// Trusted local setup only. The candidate TTL is bounded to 60 seconds.
    /// Neither this method nor revocation is exposed through the request parser.
    pub fn issue_local_grant(&mut self, ttl: Duration) -> Result<LocalGrant, InvocationError> {
        if self.disabled.load(Ordering::Acquire) {
            return Err(InvocationError::StateUnavailable);
        }
        if ttl.is_zero() || ttl > MAX_GRANT_TIME {
            return Err(InvocationError::InvalidGrantLifetime);
        }
        let expires = Instant::now()
            .checked_add(ttl)
            .ok_or(InvocationError::InvalidGrantLifetime)?;
        let identity = Arc::new(());
        let lease = self
            .lease
            .get_mut()
            .map_err(|_| InvocationError::StateUnavailable)?;
        let sampler = self
            .sampler
            .get_mut()
            .map_err(|_| InvocationError::StateUnavailable)?;
        *sampler = LinuxSummarySampler::default();
        *lease = Some(Lease {
            identity: identity.clone(),
            expires,
        });
        Ok(LocalGrant { identity })
    }

    /// Revokes the current grant. If a read is already admitted, its result
    /// cannot pass a subsequent publication check. Revocation is not a kill.
    pub fn revoke(&self) -> Result<(), InvocationError> {
        *self
            .lease
            .lock()
            .map_err(|_| InvocationError::StateUnavailable)? = None;
        Ok(())
    }

    pub fn invoke(
        &self,
        grant: &LocalGrant,
        request: &[u8],
        cancellation: &Cancellation,
    ) -> Result<Vec<u8>, InvocationError> {
        self.invoke_with(grant, request, cancellation, Instant::now, |sampler| {
            sampler.sample()
        })
    }

    /// Admit a single isolated invocation for a trusted local test fixture.
    /// The fixture supplies its own fresh, exclusively owned fixed child.
    /// Only the internal owner observes actual wait/reap and finalizes.
    /// No executable path, raw command, PID or external authority is accepted.
    /// This is not a production worker interface.
    pub fn admit_isolated_fixture<'a>(
        &'a self,
        grant: &'a LocalGrant,
        request: &[u8],
        cancellation: &'a Cancellation,
    ) -> Result<IsolatedFixturePermit<'a>, InvocationError> {
        let deadline = Instant::now()
            .checked_add(MAX_INVOCATION_TIME)
            .ok_or(InvocationError::DeadlineBeforeStart)?;
        parse_request(request, self.generation)?;
        self.check(
            grant,
            cancellation,
            deadline,
            &Instant::now,
            Checkpoint::Before,
        )?;
        let sampler = lock_available(&self.sampler)?;
        self.check(
            grant,
            cancellation,
            deadline,
            &Instant::now,
            Checkpoint::Before,
        )?;
        Ok(IsolatedFixturePermit {
            session: self,
            grant,
            cancellation,
            deadline,
            sampler,
            finalized: false,
        })
    }

    /// A trusted local owner may make a nonblocking late-reap observation
    /// after a failed invocation. It never grants, signals, reopens a PID,
    /// or enables the session again. Even Reaped is direct-child only.
    pub fn poll_retained_child_reap(&self) -> Result<RetainedChildReap, InvocationError> {
        let mut retained = lock_available(&self.unreclaimed)?;
        let Some(owner) = retained.as_mut() else {
            return Ok(RetainedChildReap::NoRetainedOwner);
        };
        if owner.poll_retained_reap() {
            // The owner has an actual consumed status; its Drop cannot
            // initiate another stop. Discard only this local ownership.
            *retained = None;
            Ok(RetainedChildReap::Reaped)
        } else {
            Ok(RetainedChildReap::Pending)
        }
    }

    fn retain_unreclaimed(&self, owner: Owner) {
        self.disabled.store(true, Ordering::Release);
        // Only the active exclusive permit may enter this path. Retain
        // the owner even if the state mutex was poisoned. No re-enable API.
        let mut retained = self.unreclaimed.lock().unwrap_or_else(|e| e.into_inner());
        // A disabled session cannot admit another owner.
        *retained = Some(owner);
    }

    fn check(
        &self,
        grant: &LocalGrant,
        cancellation: &Cancellation,
        deadline: Instant,
        clock: &impl Fn() -> Instant,
        phase: Checkpoint,
    ) -> Result<(), InvocationError> {
        self.checked_lease(grant, cancellation, deadline, clock, phase)
            .map(drop)
    }

    fn checked_lease(
        &self,
        grant: &LocalGrant,
        cancellation: &Cancellation,
        deadline: Instant,
        clock: &impl Fn() -> Instant,
        phase: Checkpoint,
    ) -> Result<MutexGuard<'_, Option<Lease>>, InvocationError> {
        if self.disabled.load(Ordering::Acquire) {
            return Err(InvocationError::StateUnavailable);
        }
        // Ordinary checks release immediately; the fixed test start gate
        // holds this guard only across one nonblocking control byte.
        let state = lock_available(&self.lease)?;
        let now = clock();
        let lease = state
            .as_ref()
            .filter(|lease| Arc::ptr_eq(&lease.identity, &grant.identity))
            .ok_or(InvocationError::Denied)?;
        if now >= lease.expires {
            return Err(InvocationError::GrantExpired);
        }
        if cancellation.requested() {
            return Err(match phase {
                Checkpoint::Before => InvocationError::CancelledBeforeStart,
                Checkpoint::InFlight => InvocationError::CancelledInFlight,
                Checkpoint::After => InvocationError::CancelledAfterReturn,
            });
        }
        if now >= deadline {
            return Err(match phase {
                Checkpoint::Before => InvocationError::DeadlineBeforeStart,
                Checkpoint::InFlight => InvocationError::DeadlineInFlight,
                Checkpoint::After => InvocationError::DeadlineAfterReturn,
            });
        }
        Ok(state)
    }

    fn invoke_with(
        &self,
        grant: &LocalGrant,
        request: &[u8],
        cancellation: &Cancellation,
        clock: impl Fn() -> Instant,
        read: impl FnOnce(&mut LinuxSummarySampler) -> SystemSummary,
    ) -> Result<Vec<u8>, InvocationError> {
        let deadline = clock()
            .checked_add(MAX_INVOCATION_TIME)
            .ok_or(InvocationError::DeadlineBeforeStart)?;
        parse_request(request, self.generation)?;
        self.check(grant, cancellation, deadline, &clock, Checkpoint::Before)?;
        let mut sampler = lock_available(&self.sampler)?;
        // Successful recheck is the admission point. Revocation/cancellation
        // after it may race with synchronous I/O, so recheck after return.
        self.check(grant, cancellation, deadline, &clock, Checkpoint::Before)?;
        let summary = read(&mut sampler);
        let result = (|| {
            self.check(grant, cancellation, deadline, &clock, Checkpoint::After)?;
            let encoded = encode(&summary)?;
            // Publication point: do not publish after a revocation already seen
            // under this lock. A later revocation does not retract emitted bytes.
            self.check(grant, cancellation, deadline, &clock, Checkpoint::After)?;
            Ok(encoded)
        })();
        if result.is_err() {
            // A discarded observation must not seed a later authorized result.
            *sampler = LinuxSummarySampler::default();
        }
        result
    }
}

/// Holds the same exclusive slot as the synchronous path. The trusted
/// fixture transfers the fresh Child to the internal collector. Only
/// observed direct-child reap may finalize; abandonment or unconfirmed
/// reap disables the session. Never expose this trusted in-process bridge
/// to untrusted callers. Session drop is best effort, not durable recovery.
#[must_use = "retain the slot until direct-child reclamation is confirmed"]
pub struct IsolatedFixturePermit<'a> {
    session: &'a LocalSummarySession,
    grant: &'a LocalGrant,
    cancellation: &'a Cancellation,
    deadline: Instant,
    sampler: MutexGuard<'a, LinuxSummarySampler>,
    finalized: bool,
}

impl IsolatedFixturePermit<'_> {
    /// Check before spawning, during the poll loop and before accepting data.
    pub fn checkpoint(&self) -> Result<(), InvocationError> {
        self.session.check(
            self.grant,
            self.cancellation,
            self.deadline,
            &Instant::now,
            Checkpoint::InFlight,
        )
    }

    /// Transfer a fresh exclusively owned, already spawned fixed fixture
    /// child. The child must have null stdin, piped stdout/stderr and no
    /// competing waiters or auto-reap policy. This method does not spawn
    /// or establish executable identity. The internal pidfd collector alone
    /// may confirm actual direct-child reap and finalize the permit.
    pub fn run_child(self, child: std::process::Child) -> Result<Vec<u8>, InvocationError> {
        self.run_owned_child(Owner::new(child))
    }

    fn run_owned_child(self, owner: Owner) -> Result<Vec<u8>, InvocationError> {
        self.run_owned_child_with(owner, None, None)
    }

    fn run_owned_child_with(
        self,
        mut owner: Owner,
        mut fence: Option<&mut CustodyFence>,
        initial_rejection: Option<InvocationError>,
    ) -> Result<Vec<u8>, InvocationError> {
        let outcome = if let Some(error) = initial_rejection {
            owner.stop(StopReason::Policy(error))
        } else {
            owner.run_guarded(|child| {
                // A custody failure is checked even when a local grant has
                // also been revoked. The direct-child owner remains responsible
                // for its original pidfd and bounded cleanup.
                if let Some(fence) = fence.as_deref_mut()
                    && let Err(error) = self.observe_bound_child(child, fence)
                {
                    return Some(StopReason::Policy(error));
                }
                self.checkpoint().err().map(StopReason::Policy)
            })
        };
        match outcome {
            Outcome::Completed(bytes) if owner.reaped() => {
                if let Some(fence) = fence {
                    self.finish_custodied_reaped(&bytes, fence)
                } else {
                    self.finish_reaped(&bytes)
                }
            }
            Outcome::Stopped(reason) if owner.reaped() => {
                if let Some(fence) = fence {
                    // Preserve a previously observed custody failure as
                    // the rejection reason. Do not require another signal.
                    let custody = self.check_custody(fence, true);
                    self.discard_reaped();
                    custody?;
                } else {
                    self.discard_reaped();
                }
                Err(match reason {
                    StopReason::Policy(error) => error,
                    StopReason::OutputLimit => InvocationError::OutputLimit,
                    StopReason::Stderr => InvocationError::WorkerStderr,
                    StopReason::WorkerFailed => InvocationError::WorkerFailed,
                    StopReason::Io => InvocationError::WorkerIo,
                })
            }
            Outcome::Unreclaimed(_reason) => {
                self.session.retain_unreclaimed(owner);
                Err(InvocationError::ChildUnreclaimed)
            }
            Outcome::ScopeUnconfirmed(_reason) => {
                self.session.retain_unreclaimed(owner);
                Err(InvocationError::ChildScopeUnconfirmed)
            }
            // Defensive fail closed if the internal contract is violated.
            _ => {
                self.session.retain_unreclaimed(owner);
                Err(InvocationError::ChildUnreclaimed)
            }
        }
    }

    // Private completion: only the internal owner or unit tests can invoke.
    fn finish_reaped(self, bytes: &[u8]) -> Result<Vec<u8>, InvocationError> {
        self.finish_reaped_with(bytes, None)
    }

    fn finish_custodied_reaped(
        self,
        bytes: &[u8],
        fence: &mut CustodyFence,
    ) -> Result<Vec<u8>, InvocationError> {
        self.finish_reaped_with(bytes, Some(fence))
    }

    fn finish_reaped_with(
        mut self,
        bytes: &[u8],
        mut fence: Option<&mut CustodyFence>,
    ) -> Result<Vec<u8>, InvocationError> {
        self.finalized = true;
        if let Some(fence) = fence.as_deref_mut() {
            self.check_custody(fence, true)?;
        }
        self.session.check(
            self.grant,
            self.cancellation,
            self.deadline,
            &Instant::now,
            Checkpoint::After,
        )?;
        let summary = worker_result::decode(bytes)?;
        let encoded = encode(&summary)?;
        if let Some(fence) = fence {
            self.check_custody(fence, true)?;
        }
        // Recheck the local grant after the last custody observation.
        // A later change cannot retract already returned bytes.
        self.session.check(
            self.grant,
            self.cancellation,
            self.deadline,
            &Instant::now,
            Checkpoint::After,
        )?;
        Ok(encoded)
    }

    // Private failure completion, reached only after observed reap.
    fn discard_reaped(mut self) {
        self.finalized = true;
    }
}

impl Drop for IsolatedFixturePermit<'_> {
    fn drop(&mut self) {
        // Independent fixtures never seed the in-process CPU baseline.
        *self.sampler = LinuxSummarySampler::default();
        if !self.finalized {
            self.session.disabled.store(true, Ordering::Release);
        }
    }
}

struct BoundedOutput {
    bytes: Vec<u8>,
    limit: usize,
    exceeded: bool,
}

impl BoundedOutput {
    fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::with_capacity(limit),
            limit,
            exceeded: false,
        }
    }
}

impl Write for BoundedOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > self.limit - self.bytes.len() {
            self.exceeded = true;
            return Err(io::Error::other("summary result exceeds budget"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn encode(summary: &SystemSummary) -> Result<Vec<u8>, InvocationError> {
    let mut output = BoundedOutput::new(MAX_RESULT_BYTES);
    serde_json::to_writer(&mut output, summary).map_err(|_| {
        if output.exceeded {
            InvocationError::OutputLimit
        } else {
            InvocationError::SerializationFailed
        }
    })?;
    Ok(output.bytes)
}

#[cfg(test)]
mod tests;
