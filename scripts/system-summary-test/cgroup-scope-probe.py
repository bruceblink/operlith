#!/usr/bin/env python3
"""Explicit Linux-only cgroup v2 experiment, not a production Worker.

Run in an isolated, non-root, delegated cgroup namespace. Only a newly
created group and this probe's fixed forked children may be affected.
Never run against a production cgroup or attach real application PIDs.
"""
import ctypes
import os
import select
import signal
import stat
import sys
import time
import uuid

CGROUP = "/sys/fs/cgroup"
TIMEOUT = 3.0
FIXTURE_LIFETIME = 12.0
DIR_FLAGS = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def read_control(group, name):
    fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_CLOEXEC, dir_fd=group)
    try:
        data = os.read(fd, 4097)
        require(len(data) <= 4096, "cgroup control exceeds fixture budget")
        return data.decode("ascii")
    finally:
        os.close(fd)


def write_control(group, name, data):
    fd = os.open(name, os.O_WRONLY | os.O_NOFOLLOW | os.O_CLOEXEC, dir_fd=group)
    try:
        require(os.write(fd, data) == len(data), "short cgroup control write")
    finally:
        os.close(fd)


def members(group):
    return {int(pid) for pid in read_control(group, "cgroup.procs").split()}


def populated(group):
    events = dict(line.split() for line in read_control(group, "cgroup.events").splitlines())
    require(events.get("populated") in {"0", "1"}, "invalid populated observation")
    return events["populated"] == "1"


def kill_scope(group, allowed):
    # The descriptor refers only to the fresh group created by this probe.
    # Reject subgroups; the fixed fixture never creates any.
    for name in os.listdir(group):
        require(not stat.S_ISDIR(os.stat(name, dir_fd=group, follow_symlinks=False).st_mode),
                "unexpected nested cgroup")
    require(members(group) <= allowed, "unexpected process in fixture cgroup")
    write_control(group, "cgroup.kill", b"1\n")


def wait_empty(group):
    end = time.monotonic() + TIMEOUT
    while populated(group):
        require(time.monotonic() < end, "cgroup remains populated")
        time.sleep(0.01)
    require(not members(group), "unexpected residual cgroup members")


def readable(fd, timeout):
    poller = select.poll()
    poller.register(fd, select.POLLIN | select.POLLHUP)
    return bool(poller.poll(max(0, int(timeout * 1000))))


def read_pid(fd):
    end = time.monotonic() + TIMEOUT
    data = bytearray()
    while len(data) < 32:
        remaining = end - time.monotonic()
        require(remaining > 0 and readable(fd, remaining), "fixture readiness timeout")
        byte = os.read(fd, 1)
        require(byte, "fixture readiness pipe closed")
        if byte == b"\n":
            require(data.isdigit(), "invalid fixture pid")
            return int(data)
        data.extend(byte)
    raise RuntimeError("fixture readiness output exceeds budget")


def reap(fd, code, status):
    require(readable(fd, TIMEOUT), "pidfd not ready")
    result = os.waitid(os.P_PIDFD, fd, os.WEXITED | os.WNOHANG)
    require(result is not None and result.si_code == code and result.si_status == status,
            "unexpected consumed child exit status")
    try:
        os.waitid(os.P_PIDFD, fd, os.WEXITED | os.WNOHANG)
    except ChildProcessError:
        return
    raise RuntimeError("child is still waitable after reap")


def set_subreaper():
    # This dedicated, single-threaded test process adopts only its own
    # orphaned fixture descendants. No global/system policy is changed.
    libc = ctypes.CDLL(None, use_errno=True)
    if libc.prctl(36, 1, 0, 0, 0) != 0:  # PR_SET_CHILD_SUBREAPER
        raise OSError(ctypes.get_errno(), "cannot become fixture subreaper")


def worker(group, control_read):
    try:
        # Join before creating any descendant; descendants inherit membership.
        write_control(group, "cgroup.procs", b"0\n")
        os.close(group)
        child = os.fork()
        if child == 0:
            os.close(control_read)
            os.close(1)
            os.close(2)
            time.sleep(FIXTURE_LIFETIME)
            os._exit(0)
        os.write(1, f"{child}\n".encode("ascii"))
        # Keep both output streams open until parent exit; the grandchild
        # has closed them. No cleanup on abnormal exit.
        if readable(control_read, FIXTURE_LIFETIME) and os.read(control_read, 1) == b"X":
            os._exit(17)
        os._exit(18)
    except BaseException:
        os._exit(70)


def cleanup_children(group, worker_fd, allowed):
    # Only invoked by the dedicated supervisor, with its own group.
    # Best-effort fallback for an incomplete readiness handshake.
    scope_error = None
    try:
        if allowed is not None and populated(group):
            kill_scope(group, allowed)
    except (OSError, RuntimeError) as error:
        # Do not retry an unconfirmed group kill. Still reclaim our own
        # direct child and wait for the fixed descendant lifetime.
        scope_error = error
    # An incomplete handshake cannot authorize cgroup.kill. The fixed
    # descendant has its own finite lifetime; wait for it instead.
    if worker_fd is not None and not readable(worker_fd, 0):
        try:
            signal.pidfd_send_signal(worker_fd, signal.SIGKILL)
        except ProcessLookupError:
            pass
    end = time.monotonic() + FIXTURE_LIFETIME + TIMEOUT
    while True:
        try:
            pid, _ = os.waitpid(-1, os.WNOHANG)
        except ChildProcessError:
            break
        if not pid:
            require(time.monotonic() < end, "fixture cleanup could not reap children")
            time.sleep(0.01)
    wait_empty(group)
    if scope_error is not None:
        raise scope_error


def worker_entry(base, group, control_read, control_write,
                 ready_read, ready_write, error_read, error_write):
    try:
        os.close(base)
        os.close(control_write)
        os.close(ready_read)
        os.close(error_read)
        os.close(0)
        os.dup2(ready_write, 1)
        os.dup2(error_write, 2)
        os.close(ready_write)
        os.close(error_write)
        worker(group, control_read)
    finally:
        # Never enter guardian cleanup from a forked fixture process.
        os._exit(70)


def run_case(base, abrupt_parent=False, crash_supervisor=False):
    name = "operlith-j1-fixture-" + uuid.uuid4().hex
    os.mkdir(name, mode=0o700, dir_fd=base)
    group = None
    fds = []
    worker_fd = None
    supervisor_fd = None
    allowed = None
    started = False
    try:
        group = os.open(name, DIR_FLAGS, dir_fd=base)
        require(not populated(group) and not members(group), "new group not empty")
        control_read, control_write = os.pipe2(os.O_CLOEXEC)
        fds.extend([control_read, control_write])
        ready_read, ready_write = os.pipe2(os.O_CLOEXEC)
        fds.extend([ready_read, ready_write])
        error_read, error_write = os.pipe2(os.O_CLOEXEC)
        fds.extend([error_read, error_write])
        if crash_supervisor:
            launch_read, launch_write = os.pipe2(os.O_CLOEXEC)
            fds.extend([launch_read, launch_write])
            supervisor = os.fork()
            if supervisor == 0:
                try:
                    os.close(launch_read)
                    parent = os.fork()
                    if parent == 0:
                        os.close(launch_write)
                        worker_entry(base, group, control_read, control_write,
                                     ready_read, ready_write, error_read, error_write)
                    # The inner supervisor retains neither group nor worker
                    # output descriptors. It cannot perform a cleanup on SIGKILL.
                    os.close(base)
                    os.close(group)
                    for fd in (control_read, control_write, ready_read, ready_write,
                               error_read, error_write):
                        os.close(fd)
                    os.write(launch_write, f"{parent}\n".encode("ascii"))
                    os.close(launch_write)
                    time.sleep(FIXTURE_LIFETIME)
                finally:
                    os._exit(71)
            started = True
            supervisor_fd = os.pidfd_open(supervisor)
            fds.append(supervisor_fd)
            os.close(launch_write)
            fds.remove(launch_write)
            parent = read_pid(launch_read)
            require(parent > 1 and parent != supervisor, "invalid worker identity")
        else:
            parent = os.fork()
            if parent == 0:
                worker_entry(base, group, control_read, control_write,
                             ready_read, ready_write, error_read, error_write)
            started = True
        for fd in (control_read, ready_write, error_write):
            os.close(fd)
            fds.remove(fd)
        worker_fd = os.pidfd_open(parent)
        fds.append(worker_fd)
        descendant = read_pid(ready_read)
        require(descendant > 1 and descendant != parent, "invalid descendant identity")
        require(members(group) == {parent, descendant}, "unexpected fixture membership")
        descendant_fd = os.pidfd_open(descendant)
        fds.append(descendant_fd)
        allowed = {parent, descendant}
        require(populated(group) and not readable(worker_fd, 0) and not readable(descendant_fd, 0),
                "fixture did not reach live two-process boundary")
        if crash_supervisor:
            require(supervisor not in members(group) and not readable(supervisor_fd, 0),
                    "inner supervisor must be alive and outside fixture scope")
            # Deliberately crash only the fresh direct-child supervisor
            # using its retained descriptor. The outer guardian stays alive.
            signal.pidfd_send_signal(supervisor_fd, signal.SIGKILL)
            reap(supervisor_fd, os.CLD_KILLED, signal.SIGKILL)
            require(os.waitid(os.P_PIDFD, worker_fd,
                              os.WEXITED | os.WNOHANG | os.WNOWAIT) is None,
                    "worker was not adopted alive by the fixture guardian")
            require(populated(group) and members(group) == {parent, descendant}
                    and not readable(worker_fd, 0) and not readable(descendant_fd, 0),
                    "fixture tree did not survive inner supervisor crash")
            print("INNER_SUPERVISOR_CRASH_OBSERVED worker_adopted=true "
                  "scope_populated=true", flush=True)
        elif abrupt_parent:
            os.write(control_write, b"X")
            reap(worker_fd, os.CLD_EXITED, 17)
            require(readable(ready_read, TIMEOUT) and os.read(ready_read, 1) == b"",
                    "direct child stdout did not close")
            require(readable(error_read, TIMEOUT) and os.read(error_read, 1) == b"",
                    "direct child stderr did not close")
            require(populated(group) and members(group) == {descendant}
                    and not readable(descendant_fd, 0),
                    "expected live descendant after direct child exit")
            print("DIRECT_EXIT_NOT_TREE_RECLAIMED stdout_eof=true stderr_eof=true "
                  "descendant_alive=true", flush=True)
        else:
            # Deliberately omit the descendant from the allowlist. The
            # refusal must not terminate either fixed fixture process.
            try:
                kill_scope(group, {parent})
            except RuntimeError as error:
                require(str(error) == "unexpected process in fixture cgroup",
                        "unexpected refusal reason")
            else:
                raise RuntimeError("mismatched membership was accepted")
            require(not readable(worker_fd, 0) and not readable(descendant_fd, 0),
                    "membership refusal terminated a fixture")
            print("GROUP_MEMBERSHIP_REJECTED both_processes_alive=true", flush=True)
        kill_scope(group, allowed)
        if not abrupt_parent:
            reap(worker_fd, os.CLD_KILLED, signal.SIGKILL)
        reap(descendant_fd, os.CLD_KILLED, signal.SIGKILL)
        wait_empty(group)
        if crash_supervisor:
            require(readable(ready_read, TIMEOUT) and os.read(ready_read, 1) == b"",
                    "worker stdout did not close")
            require(readable(error_read, TIMEOUT) and os.read(error_read, 1) == b"",
                    "worker stderr did not close")
            print("SCOPE_RECLAIMED case=supervisor_crash populated=0 members=0 "
                  "reaped=3 stdout_eof=true stderr_eof=true", flush=True)
        else:
            case = "abrupt_parent" if abrupt_parent else "cancel"
            print(f"SCOPE_RECLAIMED case={case} populated=0 members=0 reaped=2",
                  flush=True)
    finally:
        try:
            if group is not None and started:
                cleanup_children(group, supervisor_fd if crash_supervisor else worker_fd,
                                 allowed)
        finally:
            for fd in fds:
                os.close(fd)
            if group is not None:
                os.close(group)
            # No recursive deletion or modification of the parent group.
            os.rmdir(name, dir_fd=base)


def main():
    modes = (["--run-delegated-fixture"], ["--run-supervisor-crash-fixture"])
    require(sys.argv[1:] in modes, "explicit fixture flag required")
    crash_supervisor = sys.argv[1:] == ["--run-supervisor-crash-fixture"]
    require(sys.platform == "linux" and os.geteuid() != 0, "non-root Linux required")
    with open("/proc/self/cgroup", encoding="ascii") as source:
        require(source.read().strip() == "0::/", "isolated cgroup namespace required")
    with open("/proc/self/mountinfo", encoding="ascii") as source:
        require(any(line.split()[4] == CGROUP and " - cgroup2 " in line for line in source),
                "cgroup v2 mount required")
    require(hasattr(os, "P_PIDFD") and hasattr(os, "pidfd_open")
            and hasattr(signal, "pidfd_send_signal"), "pidfd support required")
    for fd in (0, 1, 2):
        os.fstat(fd)  # Avoid descriptor collisions during fixture redirection.
    set_subreaper()
    base = os.open(CGROUP, DIR_FLAGS)
    try:
        if crash_supervisor:
            run_case(base, crash_supervisor=True)
        else:
            run_case(base, abrupt_parent=False)
            run_case(base, abrupt_parent=True)
    finally:
        os.close(base)
    if crash_supervisor:
        print("SUPERVISOR_CRASH_PROBE_PASS guardian_survived=true fixture_only=true",
              flush=True)
    else:
        print("CGROUP_SCOPE_PROBE_PASS cases=2 fixture_only=true", flush=True)


if __name__ == "__main__":
    main()
