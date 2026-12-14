//! A trusted local J1 fixture boundary, not a Worker or wire interface.
use super::*;
use crate::summary::scope_recovery::kernel::Occupancy;

impl LocalSummarySession {
    /// Trusted local fixture only. The caller must establish that the
    /// original custody handles cover the fixed child it will supply.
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

    pub fn run_child(self, child: std::process::Child) -> Result<Vec<u8>, InvocationError> {
        let Self { permit, fence } = self;
        permit.run_owned_child_with(Owner::new(child), Some(fence))
    }
}

#[cfg(test)]
mod tests;
