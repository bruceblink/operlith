//! Read-only Linux cgroup v2 identity and occupancy observations.
//! The trusted launcher/recovery owner supplies an already-open directory,
//! independently trusted procfs, and the logical scope ID and generation.
//! Kernel identity fields are re-read, not copied from a journal.
//! No path selection from a request, no exported PID enumeration, no signals,
//! migration, deletion, authorization or proof of process reclamation.
//! Legacy mount IDs and inode numbers can be reused; matching persisted
//! metadata after a restart does not establish exclusive historical ownership.
use super::{ScopeIdentity, store::checkpoint::evidence::RecoveryEvidence};
use rustix::fs::{self, AtFlags, FileType, Mode, OFlags, StatxFlags};
use std::{
    fs::File,
    io::{self, Read},
    num::NonZeroU64,
    os::fd::{AsFd, OwnedFd},
};

pub mod custody;

const MAX_EVENTS_BYTES: usize = 4096;
const MAX_MEMBERS_BYTES: usize = 8192;
const BOOT_ID_BYTES: usize = 37;
const BOOT_PATH: &str = "/proc/sys/kernel/random/boot_id";
const NAMESPACE_PATH: &str = "/proc/thread-self/ns/cgroup";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KernelError {
    Io(io::ErrorKind),
    WrongFilesystem,
    InvalidFile,
    InvalidBootId,
    MissingMountId,
    InvalidIdentity,
    IdentityMismatch,
    InvalidEvents,
    InvalidMembers,
    InputLimit,
}

impl From<io::Error> for KernelError {
    fn from(error: io::Error) -> Self {
        Self::Io(error.kind())
    }
}
impl From<rustix::io::Errno> for KernelError {
    fn from(error: rustix::io::Errno) -> Self {
        io::Error::from(error).into()
    }
}

/// EmptyObserved means two populated=0 reads with an intervening empty
/// cgroup.procs read. These are not atomic; processes can migrate or start
/// afterwards. No wait/reap, pipe EOF, freeze or historical ownership claim.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Occupancy {
    EmptyObserved,
    Populated,
    Inconsistent,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KernelObservation {
    pub identity: ScopeIdentity,
    pub occupancy: Occupancy,
}

/// Correlation with a verified historical evidence archive, not authorization.
/// The evidence digest does not establish that the files are still current.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EvidenceObservation {
    pub evidence_digest: [u8; 32],
    pub kernel: KernelObservation,
}

/// Retain the exact directory fd throughout observation. The logical ID
/// and resource generation remain caller-provided claims; they cannot
/// be obtained from the cgroup filesystem.
pub struct ObservedScope {
    dir: OwnedFd,
    expected: ScopeIdentity,
}

impl ObservedScope {
    /// Bind to the already-open trusted directory, requiring all observed
    /// kernel identity fields to match the independently expected record.
    /// Does not establish that the directory is exclusively owned.
    pub fn bind(dir: OwnedFd, expected: ScopeIdentity) -> Result<Self, KernelError> {
        check_identity(&dir, expected)?;
        Ok(Self { dir, expected })
    }

    pub fn identity(&self) -> ScopeIdentity {
        self.expected
    }

    /// Recheck identity before and after bounded read-only occupancy reads.
    /// On any unavailable/invalid observation, return an error, never empty.
    pub fn observe(&self) -> Result<KernelObservation, KernelError> {
        check_identity(&self.dir, self.expected)?;
        let before = self.populated()?;
        let mut members = File::from(control_file(&self.dir, "cgroup.procs", self.expected)?);
        let mut byte = [0u8; 1];
        let has_member = members.read(&mut byte)? != 0;
        let after = self.populated()?;
        check_identity(&self.dir, self.expected)?;
        Ok(KernelObservation {
            identity: self.expected,
            occupancy: classify_occupancy(before, has_member, after),
        })
    }

    /// Bind a fresh observation to the exact authenticated evidence digest.
    /// Never promote historical contents into live ownership or permission.
    pub fn observe_evidence(
        &self,
        evidence: &RecoveryEvidence,
    ) -> Result<EvidenceObservation, KernelError> {
        if evidence.minimum().identity() != self.expected {
            return Err(KernelError::IdentityMismatch);
        }
        Ok(EvidenceObservation {
            evidence_digest: evidence.digest(),
            kernel: self.observe()?,
        })
    }

    // Point-in-time membership only. The trusted parent owns a live,
    // waitable child and supplies its PID in the current PID namespace.
    // Never return a PID list or use these bytes for signalling.
    fn contains_member(&self, expected_pid: u32) -> Result<bool, KernelError> {
        check_identity(&self.dir, self.expected)?;
        let fd = control_file(&self.dir, "cgroup.procs", self.expected)?;
        let bytes = read_bounded(fd, MAX_MEMBERS_BYTES)?;
        let found = parse_membership(&bytes, expected_pid)?;
        check_identity(&self.dir, self.expected)?;
        Ok(found)
    }

    fn populated(&self) -> Result<bool, KernelError> {
        let fd = control_file(&self.dir, "cgroup.events", self.expected)?;
        parse_events(&read_bounded(fd, MAX_EVENTS_BYTES)?)
    }
}

/// Capture candidate identity for a freshly provisioned, trusted scope.
/// Never use this to bless a different directory during recovery; compare
/// a persisted independently trusted expected identity with bind instead.
pub fn identify_new_scope(
    dir: &OwnedFd,
    scope_id: [u8; 16],
    resource_generation: NonZeroU64,
) -> Result<ScopeIdentity, KernelError> {
    if scope_id == [0; 16] {
        return Err(KernelError::InvalidIdentity);
    }
    let stat = fs::fstat(dir)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::Directory || stat.st_nlink == 0 {
        return Err(KernelError::InvalidFile);
    }
    require_cgroup(dir)?;
    let boot_id = boot_id()?;
    let namespace = fs::open(
        NAMESPACE_PATH,
        OFlags::RDONLY | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    if fs::fstatfs(&namespace)?.f_type != libc::NSFS_MAGIC {
        return Err(KernelError::WrongFilesystem);
    }
    Ok(ScopeIdentity {
        scope_id,
        boot_id,
        cgroup_namespace_inode: NonZeroU64::new(fs::fstat(&namespace)?.st_ino)
            .ok_or(KernelError::InvalidIdentity)?,
        mount_id: mount_id(dir)?,
        directory_device: stat.st_dev,
        directory_inode: NonZeroU64::new(stat.st_ino).ok_or(KernelError::InvalidIdentity)?,
        resource_generation,
    })
}

fn check_identity(dir: &OwnedFd, expected: ScopeIdentity) -> Result<(), KernelError> {
    if !expected.valid() {
        return Err(KernelError::InvalidIdentity);
    }
    let actual = identify_new_scope(dir, expected.scope_id, expected.resource_generation)?;
    if actual != expected {
        return Err(KernelError::IdentityMismatch);
    }
    Ok(())
}

// cgroup.procs is not an ordered or atomic snapshot. Duplicates are
// possible during migration; validate all records and match complete PIDs.
fn parse_membership(bytes: &[u8], expected_pid: u32) -> Result<bool, KernelError> {
    if expected_pid == 0 || expected_pid > i32::MAX as u32 {
        return Err(KernelError::InvalidMembers);
    }
    if bytes.len() > MAX_MEMBERS_BYTES {
        return Err(KernelError::InputLimit);
    }
    if bytes.is_empty() {
        return Ok(false);
    }
    let records = bytes
        .strip_suffix(b"\n")
        .ok_or(KernelError::InvalidMembers)?;
    let mut found = false;
    for record in records.split(|byte| *byte == b'\n') {
        if record.is_empty() || record[0] == b'0' || !record.iter().all(u8::is_ascii_digit) {
            return Err(KernelError::InvalidMembers);
        }
        let value = record
            .iter()
            .try_fold(0u32, |value, digit| {
                value.checked_mul(10)?.checked_add(u32::from(*digit - b'0'))
            })
            .filter(|value| *value <= i32::MAX as u32)
            .ok_or(KernelError::InvalidMembers)?;
        found |= value == expected_pid;
    }
    Ok(found)
}

fn classify_occupancy(before: bool, has_member: bool, after: bool) -> Occupancy {
    match (before, has_member, after) {
        (false, false, false) => Occupancy::EmptyObserved,
        (true, _, true) => Occupancy::Populated,
        _ => Occupancy::Inconsistent,
    }
}

fn require_cgroup(fd: &impl AsFd) -> Result<(), KernelError> {
    if fs::fstatfs(fd)?.f_type != libc::CGROUP2_SUPER_MAGIC {
        return Err(KernelError::WrongFilesystem);
    }
    Ok(())
}

fn mount_id(fd: &impl AsFd) -> Result<NonZeroU64, KernelError> {
    let stat = fs::statx(fd, "", AtFlags::EMPTY_PATH, StatxFlags::MNT_ID)?;
    if stat.stx_mask & StatxFlags::MNT_ID.bits() == 0 {
        return Err(KernelError::MissingMountId);
    }
    NonZeroU64::new(stat.stx_mnt_id).ok_or(KernelError::MissingMountId)
}

fn control_file(
    dir: &OwnedFd,
    name: &'static str,
    expected: ScopeIdentity,
) -> Result<OwnedFd, KernelError> {
    let fd = fs::openat(
        dir,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    require_cgroup(&fd)?;
    let stat = fs::fstat(&fd)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile
        || stat.st_dev != expected.directory_device
        || mount_id(&fd)? != expected.mount_id
    {
        return Err(KernelError::InvalidFile);
    }
    Ok(fd)
}

fn read_bounded(fd: OwnedFd, limit: usize) -> Result<Vec<u8>, KernelError> {
    let mut bytes = Vec::new();
    File::from(fd)
        .take((limit + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(KernelError::InputLimit);
    }
    Ok(bytes)
}

fn boot_id() -> Result<[u8; 16], KernelError> {
    let fd = fs::open(
        BOOT_PATH,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    )?;
    if fs::fstatfs(&fd)?.f_type != fs::PROC_SUPER_MAGIC {
        return Err(KernelError::WrongFilesystem);
    }
    if FileType::from_raw_mode(fs::fstat(&fd)?.st_mode) != FileType::RegularFile {
        return Err(KernelError::InvalidFile);
    }
    parse_boot_id(&read_bounded(fd, BOOT_ID_BYTES)?)
}

fn parse_boot_id(bytes: &[u8]) -> Result<[u8; 16], KernelError> {
    if bytes.len() != BOOT_ID_BYTES || bytes.last() != Some(&b'\n') {
        return Err(KernelError::InvalidBootId);
    }
    let mut result = [0; 16];
    let mut nibbles = 0;
    for (index, byte) in bytes[..36].iter().copied().enumerate() {
        if [8, 13, 18, 23].contains(&index) {
            if byte != b'-' {
                return Err(KernelError::InvalidBootId);
            }
            continue;
        }
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            _ => return Err(KernelError::InvalidBootId),
        };
        let slot = result
            .get_mut(nibbles / 2)
            .ok_or(KernelError::InvalidBootId)?;
        *slot = (*slot << 4) | digit;
        nibbles += 1;
    }
    if nibbles != 32 || result == [0; 16] {
        return Err(KernelError::InvalidBootId);
    }
    Ok(result)
}

fn parse_events(bytes: &[u8]) -> Result<bool, KernelError> {
    if bytes.len() > MAX_EVENTS_BYTES {
        return Err(KernelError::InputLimit);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| KernelError::InvalidEvents)?;
    let text = text.strip_suffix('\n').ok_or(KernelError::InvalidEvents)?;
    let mut populated = None;
    let mut names = Vec::new();
    for line in text.split('\n') {
        let (name, value) = line.split_once(' ').ok_or(KernelError::InvalidEvents)?;
        if name.is_empty()
            || !name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
            || value.is_empty()
            || !value.bytes().all(|b| b.is_ascii_digit())
            || names.contains(&name)
        {
            return Err(KernelError::InvalidEvents);
        }
        names.push(name);
        if name == "populated" {
            populated = Some(match value {
                "0" => false,
                "1" => true,
                _ => return Err(KernelError::InvalidEvents),
            });
        }
    }
    populated.ok_or(KernelError::InvalidEvents)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod membership_tests {
    use super::*;

    #[test]
    fn exact_bounded_membership() {
        assert_eq!(parse_membership(b"", 42), Ok(false));
        assert_eq!(parse_membership(b"142\n420\n", 42), Ok(false));
        assert_eq!(parse_membership(b"142\n42\n42\n", 42), Ok(true));
        assert_eq!(parse_membership(b"2147483647\n", i32::MAX as u32), Ok(true));
        for invalid in [
            &b"42"[..],
            b"42\n\n",
            b"042\n",
            b"0\n",
            b"42\n-1\n",
            b"42\n 3\n",
            b"42\n2147483648\n",
            b"42\n42949672960\n",
        ] {
            assert_eq!(
                parse_membership(invalid, 42),
                Err(KernelError::InvalidMembers)
            );
        }
        assert_eq!(
            parse_membership(b"42\n", 0),
            Err(KernelError::InvalidMembers)
        );
        assert_eq!(
            parse_membership(&vec![b'1'; MAX_MEMBERS_BYTES + 1], 42),
            Err(KernelError::InputLimit)
        );
    }
}
