//! Fixed local test gate; not a public launch API or a production authority.
//! A successful write permits only the already-owned synthetic child.
use super::*;
use rustix::{
    fs::{OFlags, fcntl_getfl, fcntl_setfl},
    io::write,
};
use std::fs::File;

impl IsolatedFixturePermit<'_> {
    // The sole write end is consumed even on failure. No retry, blocking
    // write, caller callback, or arbitrary payload while holding the lease.
    // The caller must route rejection through the original Owner cleanup.
    pub(super) fn release_fixture_gate(
        &self,
        owner: &Owner,
        fence: &mut CustodyFence,
        gate: File,
    ) -> Result<(), InvocationError> {
        let flags = fcntl_getfl(&gate).map_err(|_| InvocationError::WorkerIo)?;
        fcntl_setfl(&gate, flags | OFlags::NONBLOCK).map_err(|_| InvocationError::WorkerIo)?;
        // Re-establish actual live membership before the authorization
        // linearization point. This observation is not continuous isolation.
        self.bind_live_child(owner, fence)?;
        let lease = self.session.checked_lease(
            self.grant,
            self.cancellation,
            self.deadline,
            &Instant::now,
            Checkpoint::InFlight,
        )?;
        // revoke() uses the same mutex. Only a single fixed control byte,
        // to an already-created private nonblocking pipe, is sent here.
        // A later revocation or concurrent cancellation cannot retract it.
        let result = match write(&gate, b"G") {
            Ok(1) => Ok(()),
            _ => Err(InvocationError::WorkerIo),
        };
        drop(lease);
        result
    }
}
