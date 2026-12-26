use super::*;
use std::{
    fs as stdfs,
    os::unix::fs::{DirBuilderExt, PermissionsExt, symlink},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;
const DATA: &[u8] = b"fixed worker image bytes";

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> std::io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "operlith-worker-image-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        stdfs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }
    fn dir(&self) -> rustix::io::Result<OwnedFd> {
        fs::open(
            &self.0,
            OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
    }
    fn write(&self, bytes: &[u8], mode: u32) -> std::io::Result<()> {
        let path = self.0.join(WORKER_NAME);
        stdfs::write(&path, bytes)?;
        stdfs::set_permissions(path, stdfs::Permissions::from_mode(mode))
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = stdfs::remove_dir_all(&self.0);
    }
}
fn uid() -> u32 {
    rustix::process::geteuid().as_raw()
}

#[test]
fn fixed_image_rejects_bad_metadata_before_copy() -> TestResult {
    let f = Fixture::new()?;
    let dir = f.dir()?;
    let expect = |error| {
        assert_eq!(open_pinned(dir.as_fd(), uid()).err(), Some(error));
    };
    expect(WorkerImageError::InvalidFile);
    f.write(DATA, 0o600)?;
    expect(WorkerImageError::InvalidFile);
    for mode in [0o722, 0o4700, 0o2700, 0o1700] {
        f.write(DATA, mode)?;
        expect(WorkerImageError::InvalidFile);
    }
    f.write(b"", 0o700)?;
    expect(WorkerImageError::SizeLimit);
    f.write(DATA, 0o700)?;
    assert_eq!(
        open_pinned(dir.as_fd(), uid()).map(|(_, _, len)| len),
        Ok(DATA.len() as u64)
    );
    let wrong_uid = uid().wrapping_add(1);
    assert_eq!(
        open_pinned(dir.as_fd(), wrong_uid).err(),
        Some(WorkerImageError::InvalidDirectory)
    );
    stdfs::set_permissions(&f.0, stdfs::Permissions::from_mode(0o722))?;
    expect(WorkerImageError::InvalidDirectory);
    stdfs::set_permissions(&f.0, stdfs::Permissions::from_mode(0o700))?;
    stdfs::hard_link(f.0.join(WORKER_NAME), f.0.join("alias"))?;
    expect(WorkerImageError::InvalidFile);
    stdfs::remove_file(f.0.join("alias"))?;
    let file = stdfs::OpenOptions::new()
        .write(true)
        .open(f.0.join(WORKER_NAME))?;
    file.set_len(MAX_WORKER_IMAGE_BYTES + 1)?;
    expect(WorkerImageError::SizeLimit);
    stdfs::remove_file(f.0.join(WORKER_NAME))?;
    symlink("other", f.0.join(WORKER_NAME))?;
    expect(WorkerImageError::InvalidFile);
    stdfs::remove_file(f.0.join(WORKER_NAME))?;
    fs::mknodat(
        &dir,
        WORKER_NAME,
        FileType::Fifo,
        Mode::RUSR | Mode::WUSR,
        0,
    )?;
    expect(WorkerImageError::InvalidFile);
    Ok(())
}

#[test]
#[ignore = "requires Linux executable memfd and complete seals"]
fn real_sealed_image_is_independent_of_source_and_rejects_digest_mismatch() -> TestResult {
    let f = Fixture::new()?;
    f.write(DATA, 0o700)?;
    let dir = f.dir()?;
    let digest: [u8; 32] = Sha256::digest(DATA).into();
    assert_eq!(
        prepare_worker_image(dir.as_fd(), uid(), [0; 32]).err(),
        Some(WorkerImageError::DigestMismatch)
    );
    let image = prepare_worker_image(dir.as_fd(), uid(), digest).map_err(|e| format!("{e:?}"))?;
    assert_eq!(image.digest(), digest);
    assert_eq!(image.byte_len(), DATA.len() as u64);
    assert!(fs::fcntl_get_seals(image.descriptor())?.contains(REQUIRED_SEALS));
    assert!(fcntl_getfd(image.descriptor())?.contains(FdFlags::CLOEXEC));
    f.write(b"changed source", 0o700)?;
    stdfs::remove_file(f.0.join(WORKER_NAME))?;
    f.write(b"replacement source", 0o700)?;
    let mut bytes = [0; DATA.len()];
    assert_eq!(
        rustix::io::pread(image.descriptor(), &mut bytes, 0)?,
        DATA.len()
    );
    assert_eq!(&bytes, DATA);
    assert!(rustix::io::pwrite(image.descriptor(), b"x", 0).is_err());
    assert!(fs::ftruncate(image.descriptor(), 0).is_err());
    assert!(fs::ftruncate(image.descriptor(), DATA.len() as u64 + 1).is_err());
    assert!(fs::fchmod(image.descriptor(), Mode::RUSR).is_err());
    assert_eq!(
        prepare_worker_image(dir.as_fd(), uid(), digest).err(),
        Some(WorkerImageError::DigestMismatch)
    );
    Ok(())
}
