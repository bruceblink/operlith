//! J1-A isolated local admission prototype. No Agent registration or wire API.
//! Only a trusted local fixture owns the session and may issue/revoke grants.
//! The synchronous sampler is not interruptible: budget/cancel checks suppress
//! late results after return, not a hard execution deadline.
use super::{LinuxSummarySampler, SystemSummary};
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

pub const CAPABILITY: &str = "ramag.system.get_metrics";
pub const CAPABILITY_VERSION: u32 = 1;
pub const RESOURCE: &str = "local:system-summary";
pub const MAX_REQUEST_BYTES: usize = 8 * 1024;
pub const MAX_RESULT_BYTES: usize = 64 * 1024;
pub const MAX_INVOCATION_TIME: Duration = Duration::from_secs(5);
const MAX_GRANT_TIME: Duration = Duration::from_secs(60);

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
    OutputLimit,
    SerializationFailed,
    StateUnavailable,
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
}

impl LocalSummarySession {
    pub fn new(generation: NonZeroU64) -> Self {
        Self {
            generation,
            lease: Mutex::new(None),
            sampler: Mutex::new(LinuxSummarySampler::default()),
        }
    }

    /// Trusted local setup only. The candidate TTL is bounded to 60 seconds.
    /// Neither this method nor revocation is exposed through the request parser.
    pub fn issue_local_grant(&mut self, ttl: Duration) -> Result<LocalGrant, InvocationError> {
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

    fn check(
        &self,
        grant: &LocalGrant,
        cancellation: &Cancellation,
        deadline: Instant,
        clock: &impl Fn() -> Instant,
        phase: Checkpoint,
    ) -> Result<(), InvocationError> {
        // The policy lock is held only for this check, never across source I/O.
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
                Checkpoint::After => InvocationError::CancelledAfterReturn,
            });
        }
        if now >= deadline {
            return Err(match phase {
                Checkpoint::Before => InvocationError::DeadlineBeforeStart,
                Checkpoint::After => InvocationError::DeadlineAfterReturn,
            });
        }
        Ok(())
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
