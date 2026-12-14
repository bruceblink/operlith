//! A trusted local J1 fixture boundary, not a Worker or wire interface.
use super::*;
use crate::summary::scope_recovery::kernel::Occupancy;

impl LocalSummarySession {
    /// Trusted local fixture only. The caller supplies a fresh, live fixed
    /// child already joined to the original scope; handoff checks membership.
    /// The caller still owns trusted launch and continuous confinement.
    /// This adds a live fence to the existing local admission, not a
    /// production spawn interface or a grant inferred from a journal.
    pub fn admit_custodied_fixture<'a>(
        &'a self,
        grant: &'a LocalGrant,
        request: &[u8],
        cancellation: &'a Cancellation,
        fence: &'a mut CustodyFence,
    ) -> Result<CustodiedFixturePermit<'a>, InvocationError> {
        if fence.identity().resource_generation != self.generation {
            return Err(InvocationError::Denied);
        }
        let permit = self.admit_isolated_fixture(grant, request, cancellation)?;
        // Refuse reuse of a scope with residual resources before spawning.
        // On failure the unfinished permit disables the local session.
        permit.check_custody(fence, true)?;
        permit.checkpoint()?;
        Ok(CustodiedFixturePermit { permit, fence })
    }
}

impl IsolatedFixturePermit<'_> {
    fn bind_live_child(
        &self,
        owner: &Owner,
        fence: &mut CustodyFence,
    ) -> Result<(), InvocationError> {
        let result = (|| {
            let pid = owner
                .live_pid()
                .map_err(|_| InvocationError::ChildMembershipUnconfirmed)?
                .ok_or(InvocationError::ChildMembershipUnconfirmed)?;
            let member = fence
                .contains_member(pid)
                .map_err(|_| InvocationError::CustodyUnavailable)?;
            if !member || owner.live_pid().ok() != Some(Some(pid)) {
                return Err(InvocationError::ChildMembershipUnconfirmed);
            }
            Ok(())
        })();
        if result.is_err() {
            self.session.disabled.store(true, Ordering::Release);
        }
        result
    }

    /// Sample membership before each collection iteration, using the same
    /// original child identity. Natural exit during an observation is not
    /// treated as proof of membership or reclamation; the existing wait,
    /// both EOFs, final empty scope and policy checks still govern output.
    pub(super) fn observe_bound_child(
        &self,
        owner: &Owner,
        fence: &mut CustodyFence,
    ) -> Result<(), InvocationError> {
        let result = (|| {
            let Some(pid) = owner
                .live_pid()
                .map_err(|_| InvocationError::ChildMembershipUnconfirmed)?
            else {
                return self.check_custody(fence, false);
            };
            let member = fence
                .sample_live_member(pid)
                .map_err(|_| InvocationError::CustodyUnavailable)?;
            let after = owner
                .live_pid()
                .map_err(|_| InvocationError::ChildMembershipUnconfirmed)?;
            check_observed_membership(pid, member, after)
        })();
        if result.is_err() {
            self.session.disabled.store(true, Ordering::Release);
        }
        result
    }

    pub(super) fn check_custody(
        &self,
        fence: &mut CustodyFence,
        require_empty: bool,
    ) -> Result<(), InvocationError> {
        let result = match fence.observe() {
            Ok(observation)
                if !require_empty || observation.occupancy == Occupancy::EmptyObserved =>
            {
                Ok(())
            }
            Ok(_) => Err(InvocationError::ChildScopeUnconfirmed),
            Err(_) => Err(InvocationError::CustodyUnavailable),
        };
        if result.is_err() {
            // Even actual direct-child reap does not restore a lost scope
            // or justify subsequent invocations on this local session.
            self.session.disabled.store(true, Ordering::Release);
        }
        result
    }
}

// A negative observation remains a rejection even if the child exits
// during the read. Positive membership plus observed exit may proceed to
// the existing actual wait/EOF/final empty-scope checks, not to publication.
fn check_observed_membership(
    pid: u32,
    member: bool,
    after: Option<u32>,
) -> Result<(), InvocationError> {
    match (member, after) {
        (true, Some(current)) if current == pid => Ok(()),
        (true, None) => Ok(()),
        _ => Err(InvocationError::ChildMembershipUnconfirmed),
    }
}

/// A local fixture permit retaining its original custody observation
/// context. Only the caller's already owned fixed direct child is accepted.
/// No path, PID, executable selection, or worker/network authorization.
#[must_use = "retain the slot until direct-child reclamation is confirmed"]
pub struct CustodiedFixturePermit<'a> {
    permit: IsolatedFixturePermit<'a>,
    fence: &'a mut CustodyFence,
}

impl CustodiedFixturePermit<'_> {
    pub fn checkpoint(&mut self) -> Result<(), InvocationError> {
        self.permit.check_custody(self.fence, true)?;
        self.permit.checkpoint()
    }

    /// Accept only a live, already-joined direct child. The retained pidfd
    /// brackets bounded membership observations at handoff and collection.
    /// Migration between observations is not prevented. Failures still
    /// transfer cleanup to Owner.
    pub fn run_child(self, child: std::process::Child) -> Result<Vec<u8>, InvocationError> {
        let Self { permit, fence } = self;
        let owner = Owner::new(child);
        let rejection = permit.bind_live_child(&owner, fence).err();
        permit.run_owned_child_with(owner, Some(fence), rejection)
    }
}

#[cfg(test)]
mod start_gate;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod observed_membership_tests {
    use super::*;

    #[test]
    fn absence_is_not_excused_by_an_exit_race() {
        assert_eq!(check_observed_membership(42, true, Some(42)), Ok(()));
        assert_eq!(check_observed_membership(42, true, None), Ok(()));
        for (member, after) in [(false, Some(42)), (false, None), (true, Some(43))] {
            assert_eq!(
                check_observed_membership(42, member, after),
                Err(InvocationError::ChildMembershipUnconfirmed)
            );
        }
    }
}
