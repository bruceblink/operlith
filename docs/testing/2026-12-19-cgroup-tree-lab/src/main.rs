use cgroup_tree_lab::populated;
use std::{
    fs, io,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
type R<T> = Result<T, Box<dyn std::error::Error>>;
fn check(ok: bool, msg: &str) -> R<()> {
    if ok {
        Ok(())
    } else {
        Err(msg.to_owned().into())
    }
}
fn cv(n: libc::c_long) -> io::Result<libc::c_long> {
    if n < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(n)
    }
}
fn until(mut f: impl FnMut() -> R<bool>) -> R<()> {
    let end = Instant::now() + Duration::from_secs(4);
    loop {
        if f()? {
            return Ok(());
        }
        check(Instant::now() < end, "observation timed out")?;
        thread::sleep(Duration::from_millis(2));
    }
}
fn procs(p: &Path) -> R<Vec<i32>> {
    Ok(fs::read_to_string(p.join("cgroup.procs"))?
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()?)
}
fn pop(p: &Path) -> R<bool> {
    Ok(populated(&fs::read_to_string(p.join("cgroup.events"))?)?)
}
fn pidfd(pid: i32) -> R<OwnedFd> {
    let fd = cv(unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) })?;
    Ok(unsafe { OwnedFd::from_raw_fd(fd as i32) })
}
fn wait_fd(fd: &OwnedFd, reap: bool) -> R<Option<(i32, i32)>> {
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    let flags = libc::WEXITED | libc::WNOHANG | if reap { 0 } else { libc::WNOWAIT };
    cv(unsafe { libc::waitid(libc::P_PIDFD, fd.as_raw_fd() as u32, &mut info, flags) } as _)?;
    Ok(if unsafe { info.si_pid() } == 0 {
        None
    } else {
        Some((info.si_code, unsafe { info.si_status() }))
    })
}
fn reap_fd(fd: &OwnedFd, expected: i32) -> R<()> {
    until(|| match wait_fd(fd, true)? {
        None => Ok(false),
        Some(s) => {
            check(
                s == (
                    if expected == 0 {
                        libc::CLD_EXITED
                    } else {
                        libc::CLD_KILLED
                    },
                    expected,
                ),
                "unexpected leader exit status",
            )?;
            Ok(true)
        }
    })?;
    let e = wait_fd(fd, true).unwrap_err();
    check(
        e.downcast_ref::<io::Error>()
            .and_then(io::Error::raw_os_error)
            == Some(libc::ECHILD),
        "expected ECHILD after reap",
    )
}
// The supervisor is intentionally single-threaded before all forks.
// Children run only fixed, bounded fixtures and never exec untrusted code.
fn fork_child(f: impl FnOnce() -> R<()>) -> R<i32> {
    let p = cv(unsafe { libc::fork() } as _)? as i32;
    if p == 0 {
        let code = match f() {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("fixture error: {e}");
                70
            }
        };
        unsafe { libc::_exit(code) }
    }
    Ok(p)
}
fn mark(p: &Path, name: &str) -> R<()> {
    let tmp = p.join(format!(".{name}-{}", std::process::id()));
    fs::write(&tmp, std::process::id().to_string())?;
    fs::rename(tmp, p.join(name))?;
    Ok(())
}
fn await_mark(p: &Path, name: &str) -> R<()> {
    until(|| Ok(p.join(name).exists()))
}
fn idle() {
    thread::sleep(Duration::from_secs(12));
}
fn move_self(p: &Path) -> R<()> {
    fs::write(p.join("cgroup.procs"), std::process::id().to_string())?;
    Ok(())
}
fn fixture(group: &Path, nested: &Path, control: &Path, mode: &str) -> R<()> {
    move_self(group)?;
    fork_child(|| {
        move_self(nested)?;
        fork_child(|| {
            mark(control, "leaf")?;
            idle();
            Ok(())
        })?;
        mark(control, "branch")?;
        if mode.starts_with("race") {
            await_mark(control, "release")?;
            for i in 0..16 {
                fork_child(|| {
                    idle();
                    Ok(())
                })?;
                if i == 0 {
                    mark(control, "first-fork")?;
                }
                thread::sleep(Duration::from_millis(1));
            }
        }
        idle();
        Ok(())
    })?;
    mark(control, "leader")?;
    if mode == "parent-exit" {
        await_mark(control, "exit")?;
        return Ok(());
    }
    idle();
    Ok(())
}
fn reap_rest() -> R<usize> {
    let mut count = 0;
    until(|| {
        let mut s = 0;
        let p = unsafe { libc::waitpid(-1, &mut s, libc::WNOHANG) };
        if p > 0 {
            check(
                libc::WIFSIGNALED(s) && libc::WTERMSIG(s) == libc::SIGKILL,
                "descendant did not die by SIGKILL",
            )?;
            count += 1;
            Ok(false)
        } else if p == 0 {
            Ok(false)
        } else if io::Error::last_os_error().raw_os_error() == Some(libc::ECHILD) {
            Ok(true)
        } else {
            Err(io::Error::last_os_error().into())
        }
    })?;
    Ok(count)
}
fn kill_scope(group: &Path, nested: &Path) -> R<()> {
    let me = std::process::id() as i32;
    check(
        !procs(group)?.contains(&me) && !procs(nested)?.contains(&me),
        "supervisor in kill scope",
    )?;
    fs::write(group.join("cgroup.kill"), "1")?;
    Ok(())
}
fn run_case(parent: &Path, mode: &str) -> R<()> {
    let tag = format!(
        "cg-tree-lab-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    );
    let group = parent.join(&tag);
    let nested = group.join("nested");
    let control = std::env::temp_dir().join(&tag);
    fs::create_dir(&control)?;
    if let Err(e) = fs::create_dir(&group) {
        fs::remove_dir(&control)?;
        return Err(e.into());
    }
    println!("scope={}", group.display());
    let result = (|| -> R<()> {
        fs::create_dir(&nested)?;
        check(
            fs::read_to_string(group.join("cgroup.type"))?.trim() == "domain",
            "not a domain cgroup",
        )?;
        check(
            !pop(&group)? && procs(&group)?.is_empty() && procs(&nested)?.is_empty(),
            "fresh scope not empty",
        )?;
        // Check writable kill interface before starting any process.
        let _kill = fs::OpenOptions::new()
            .write(true)
            .open(group.join("cgroup.kill"))?;
        // No external admission in this closed fixture. Only descendants may fork.
        let leader = fork_child(|| fixture(&group, &nested, &control, mode))?;
        let fd = pidfd(leader)?;
        for name in ["leader", "branch", "leaf"] {
            await_mark(&control, name)?;
        }
        let branch: i32 = fs::read_to_string(control.join("branch"))?.parse()?;
        let leaf: i32 = fs::read_to_string(control.join("leaf"))?.parse()?;
        let root_members = procs(&group)?;
        let nested_members = procs(&nested)?;
        check(
            root_members == vec![leader]
                && nested_members.len() == 2
                && nested_members.contains(&branch)
                && nested_members.contains(&leaf)
                && pop(&group)?,
            "unexpected membership before cancellation",
        )?;
        check(
            wait_fd(&fd, false)?.is_none(),
            "leader unexpectedly waitable",
        )?;
        // Negative control: waitid on a non-child pidfd cannot reap it.
        let leaf_fd = pidfd(leaf)?;
        let err = wait_fd(&leaf_fd, false).unwrap_err();
        check(
            err.downcast_ref::<io::Error>()
                .and_then(io::Error::raw_os_error)
                == Some(libc::ECHILD),
            "non-child waitid did not return ECHILD",
        )?;
        println!(
            "{mode}: pre root=1 nested=2 populated=1 leader_waitable=false nonchild_wait=ECHILD"
        );
        let mut leader_reaped = false;
        if mode == "pidfd-only" {
            cv(unsafe {
                libc::syscall(
                    libc::SYS_pidfd_send_signal,
                    fd.as_raw_fd(),
                    libc::SIGKILL,
                    std::ptr::null::<libc::siginfo_t>(),
                    0,
                )
            })?;
            reap_fd(&fd, libc::SIGKILL)?;
            leader_reaped = true;
        } else if mode == "parent-exit" {
            mark(&control, "exit")?;
            reap_fd(&fd, 0)?;
            leader_reaped = true;
        }
        if leader_reaped {
            check(
                procs(&group)?.is_empty() && procs(&nested)?.len() == 2 && pop(&group)?,
                "negative control missing surviving descendants",
            )?;
            println!("{mode}: leader_reaped=true root=0 nested=2 populated=1");
        }
        if mode == "race-after-fork" || mode == "race-release" {
            mark(&control, "release")?;
            if mode == "race-after-fork" {
                await_mark(&control, "first-fork")?;
            }
        }
        let before = Instant::now();
        kill_scope(&group, &nested)?;
        until(|| Ok(!pop(&group)?))?;
        check(
            procs(&group)?.is_empty() && procs(&nested)?.is_empty() && !pop(&nested)?,
            "subtree still occupied",
        )?;
        let elapsed = before.elapsed().as_micros();
        if !leader_reaped {
            reap_fd(&fd, libc::SIGKILL)?;
        }
        let reaped = reap_rest()?;
        check(
            (2..=18).contains(&reaped),
            "unexpected descendant reap count",
        )?;
        if !mode.starts_with("race") || mode == "race-before-release" {
            check(reaped == 2, "unexpected extra descendants")?;
        }
        if mode == "race-after-fork" {
            check(reaped >= 3, "no fork before cancellation")?;
        }
        println!("{mode}: kill_write=ok populated=0 root=0 nested=0 direct_reaped=1 adopted_reaped={reaped} drain_us={elapsed} ECHILD=true");
        Ok(())
    })();
    // Error handling: only the fresh scope created by this invocation.
    // If setup failed before children started, no kill is needed.
    if result.is_err() && nested.exists() && pop(&group).unwrap_or(false) {
        if let Err(e) = kill_scope(&group, &nested).and_then(|_| until(|| Ok(!pop(&group)?))) {
            eprintln!("cleanup blocked: {e}; retained scope {}", group.display());
        }
    }
    if result.is_err() {
        // finite fixture; reap any adopted children without signaling outside cgroup
        let end = Instant::now() + Duration::from_secs(14);
        while Instant::now() < end {
            let pid = unsafe { libc::waitpid(-1, std::ptr::null_mut(), libc::WNOHANG) };
            if pid < 0 && io::Error::last_os_error().raw_os_error() == Some(libc::ECHILD) {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
    if nested.exists() {
        fs::remove_dir(&nested)?;
    }
    fs::remove_dir(&group)?;
    fs::remove_dir_all(&control)?;
    println!("{mode}: scope_removed=true");
    result
}
fn main() -> R<()> {
    let mut args = std::env::args_os().skip(1);
    let parent = PathBuf::from(
        args.next()
            .ok_or("usage: cgroup-tree-lab <explicit-delegated-parent> [rounds]")?,
    )
    .canonicalize()?;
    let rounds: usize = args
        .next()
        .map(|s| s.to_string_lossy().parse())
        .transpose()?
        .unwrap_or(1);
    check(
        (1..=30).contains(&rounds) && args.next().is_none(),
        "rounds must be 1..30",
    )?;
    check(unsafe { libc::geteuid() } != 0, "refuse root execution")?;
    check(
        parent.starts_with("/sys/fs/cgroup") && parent != Path::new("/sys/fs/cgroup"),
        "refuse root or non-cgroup parent",
    )?;
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(parent.as_os_str().as_bytes())?;
    let mut stat = unsafe { std::mem::zeroed::<libc::statfs>() };
    cv(unsafe { libc::statfs(c.as_ptr(), &mut stat) } as _)?;
    check(stat.f_type as u64 == 0x63677270, "not cgroup v2 filesystem")?;
    check(
        parent.join("cgroup.controllers").is_file(),
        "missing v2 controllers",
    )?;
    cv(unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) } as _)?;
    for i in 1..=rounds {
        println!("round={i}");
        for mode in [
            "nested",
            "pidfd-only",
            "parent-exit",
            "race-before-release",
            "race-after-fork",
            "race-release",
        ] {
            run_case(&parent, mode)?;
        }
    }
    Ok(())
}
