// Fixed private socketpair protocol for the local test only. No listener,
// endpoint discovery, PID lookup or path-based recovery. Only the two
// retained descriptors are transferred; ancillary data is bounded.
use super::super::{TestResult, ok};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    io::{FdFlags, fcntl_getfd},
    net::{
        RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, ReturnFlags, SendAncillaryBuffer,
        SendAncillaryMessage, SendFlags, UCred, recvmsg, sendmsg,
    },
};
use std::{
    io::{IoSlice, IoSliceMut},
    mem::MaybeUninit,
    os::fd::{AsFd, BorrowedFd, OwnedFd},
};

pub(super) fn ready(fd: &impl AsFd, seconds: i64) -> TestResult<bool> {
    let mut fds = [PollFd::new(fd, PollFlags::IN | PollFlags::HUP)];
    let timeout = Timespec {
        tv_sec: seconds,
        tv_nsec: 0,
    };
    let count = ok(poll(&mut fds, Some(&timeout)))?;
    let flags = fds[0].revents();
    if flags.intersects(PollFlags::ERR | PollFlags::NVAL) {
        return Err("fixture poll failed".into());
    }
    Ok(count != 0 && flags.intersects(PollFlags::IN | PollFlags::HUP))
}

pub(super) fn send(fd: &impl AsFd, message: &[u8], descriptors: &[BorrowedFd<'_>]) -> TestResult {
    if message.is_empty() || message.len() > 64 || descriptors.len() > 2 {
        return Err("invalid fixed fixture packet".into());
    }
    let mut buffer = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(2))];
    let mut control = SendAncillaryBuffer::new(&mut buffer);
    if !descriptors.is_empty() && !control.push(SendAncillaryMessage::ScmRights(descriptors)) {
        return Err("fixture ancillary capacity exceeded".into());
    }
    let count = ok(sendmsg(
        fd,
        &[IoSlice::new(message)],
        &mut control,
        SendFlags::NOSIGNAL | SendFlags::DONTWAIT,
    ))?;
    if count != message.len() {
        return Err("short fixture packet".into());
    }
    Ok(())
}

pub(super) fn receive(
    fd: &impl AsFd,
    message: &[u8],
    expected_count: usize,
) -> TestResult<Vec<OwnedFd>> {
    receive_checked(fd, message, expected_count, None)
}

fn receive_checked(
    fd: &impl AsFd,
    message: &[u8],
    expected_count: usize,
    expected_sender: Option<UCred>,
) -> TestResult<Vec<OwnedFd>> {
    if message.is_empty() || message.len() > 64 || expected_count > 2 {
        return Err("invalid expected fixture packet".into());
    }
    if !ready(fd, 5)? {
        return Err("fixture channel deadline".into());
    }
    let mut payload = [0u8; 64];
    let mut buffer = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(2), ScmCredentials(1))];
    let mut control = RecvAncillaryBuffer::new(&mut buffer);
    let result = ok(recvmsg(
        fd,
        &mut [IoSliceMut::new(&mut payload)],
        &mut control,
        RecvFlags::CMSG_CLOEXEC | RecvFlags::DONTWAIT,
    ))?;
    let mut received = Vec::new();
    let mut sender = None;
    for ancillary in control.drain() {
        match ancillary {
            RecvAncillaryMessage::ScmRights(fds) => received.extend(fds),
            RecvAncillaryMessage::ScmCredentials(credentials) if sender.is_none() => {
                sender = Some(credentials);
            }
            _ => return Err("unexpected fixture ancillary type".into()),
        }
    }
    if result
        .flags
        .intersects(ReturnFlags::TRUNC | ReturnFlags::CTRUNC)
        || payload.get(..result.bytes) != Some(message)
        || received.len() != expected_count
        || sender != expected_sender
    {
        return Err("unexpected or truncated fixture packet".into());
    }
    for received_fd in &received {
        if !ok(fcntl_getfd(received_fd))?.contains(FdFlags::CLOEXEC) {
            return Err("received fixture descriptor not CLOEXEC".into());
        }
    }
    Ok(received)
}

#[test]
fn private_packet_requires_exact_payload_and_descriptor_count() -> TestResult {
    use rustix::fs::{self, Mode, OFlags};
    use rustix::net::{AddressFamily, SocketFlags, SocketType, socketpair};
    let (left, right) = ok(socketpair(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::CLOEXEC,
        None,
    ))?;
    let dir = ok(fs::open(
        "/proc",
        OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    ))?;
    send(&left, b"fixed", &[dir.as_fd(), dir.as_fd()])?;
    let fds = receive(&right, b"fixed", 2)?;
    assert_eq!(fds.len(), 2);
    drop(fds);
    send(&left, b"wrong", &[dir.as_fd()])?;
    assert!(receive(&right, b"fixed", 1).is_err());
    send(&left, b"fixed", &[])?;
    assert!(receive(&right, b"fixed", 2).is_err());
    send(&left, b"fixed", &[dir.as_fd(), dir.as_fd()])?;
    assert!(receive(&right, b"fixed", 0).is_err());
    assert!(send(&left, b"", &[]).is_err());
    assert!(send(&left, &[1; 65], &[]).is_err());
    assert!(send(&left, b"fixed", &[dir.as_fd(); 3]).is_err());

    // Bypass the fixture's bounded sender to exercise kernel truncation.
    let oversized = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(4))];
    let mut oversized = oversized;
    let mut control = SendAncillaryBuffer::new(&mut oversized);
    let descriptors = [dir.as_fd(); 4];
    assert!(control.push(SendAncillaryMessage::ScmRights(&descriptors)));
    assert_eq!(
        ok(sendmsg(
            &left,
            &[IoSlice::new(b"fixed")],
            &mut control,
            SendFlags::NOSIGNAL | SendFlags::DONTWAIT
        ))?,
        5
    );
    assert!(receive(&right, b"fixed", 2).is_err());
    assert_eq!(
        ok(sendmsg(
            &left,
            &[IoSlice::new(&[1; 65])],
            &mut SendAncillaryBuffer::default(),
            SendFlags::NOSIGNAL | SendFlags::DONTWAIT
        ))?,
        65
    );
    assert!(receive(&right, b"fixed", 0).is_err());

    // The next valid packet still works after all rejects.
    send(&left, b"fixed", &[])?;
    assert!(receive(&right, b"fixed", 0)?.is_empty());
    Ok(())
}

mod direct_sender;
pub(super) use direct_sender::DirectSender;
