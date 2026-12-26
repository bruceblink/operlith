/*
 * Fixed Linux cgroup v2 experiment. Not a launcher or Worker interface.
 * Requires an explicitly selected non-root isolated delegated namespace.
 * Creates only its own fresh scope, never migrates or signals other processes.
 */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <linux/magic.h>
#include <linux/sched.h>
#include <poll.h>
#include <signal.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/types.h>
#include <sys/vfs.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

enum { TIMEOUT_MS = 3000, TEXT_LIMIT = 4096 };

static int read_text_at(int dir, const char *name, char *out, size_t size) {
    int fd = openat(dir, name, O_RDONLY | O_NOFOLLOW | O_CLOEXEC);
    if (fd < 0)
        return -1;
    size_t used = 0;
    int result = -1;
    while (used < size - 1) {
        ssize_t n = read(fd, out + used, size - 1 - used);
        if (n < 0 && errno == EINTR)
            continue;
        if (n < 0)
            break;
        if (n == 0) {
            out[used] = '\0';
            result = 0;
            break;
        }
        used += (size_t)n;
    }
    close(fd);
    return result;
}

static bool populated_is(int group, bool populated) {
    char text[TEXT_LIMIT + 2];
    if (read_text_at(group, "cgroup.events", text, sizeof(text)) != 0)
        return false;
    const char *expected = populated ? "populated 1" : "populated 0";
    unsigned count = 0;
    char *save = NULL;
    for (char *line = strtok_r(text, "\n", &save); line;
         line = strtok_r(NULL, "\n", &save)) {
        if (strncmp(line, "populated ", 10) == 0) {
            if (strcmp(line, expected) != 0)
                return false;
            ++count;
        }
    }
    return count == 1;
}

static bool members_are(int group, const char *expected) {
    char text[TEXT_LIMIT + 2];
    return read_text_at(group, "cgroup.procs", text, sizeof(text)) == 0 &&
           strcmp(text, expected) == 0;
}

static bool group_empty(int group) {
    return populated_is(group, false) && members_are(group, "") &&
           populated_is(group, false);
}

static bool ready(int fd) {
    struct pollfd item = {.fd = fd, .events = POLLIN | POLLHUP};
    int result = poll(&item, 1, TIMEOUT_MS);
    return result == 1 && (item.revents & (POLLIN | POLLHUP)) != 0 &&
           (item.revents & (POLLERR | POLLNVAL)) == 0;
}

static bool read_marker(int fd, char expected) {
    char marker = 0;
    return ready(fd) && read(fd, &marker, 1) == 1 && marker == expected;
}

static long create_in_group(int group, int *pidfd) {
    struct clone_args args = {
        .flags = CLONE_INTO_CGROUP | CLONE_PIDFD,
        .pidfd = (uint64_t)(uintptr_t)pidfd,
        .exit_signal = SIGCHLD,
        .cgroup = (uint64_t)group,
    };
    /* No fork or post-creation migration fallback. */
    return syscall(SYS_clone3, &args, sizeof(args));
}

static _Noreturn void fixed_child(int base, int group, int ready_pipe[2],
                                  int release_pipe[2], const char *expected) {
    char current[TEXT_LIMIT + 2];
    /* The first observation in the fixed child, before sending readiness.
     * No write to cgroup.procs, no exec, no request or user data. */
    if (read_text_at(AT_FDCWD, "/proc/self/cgroup", current, sizeof(current)) != 0 ||
        strcmp(current, expected) != 0)
        _exit(71);
    close(base);
    close(group);
    close(ready_pipe[0]);
    close(release_pipe[1]);
    if (write(ready_pipe[1], "R", 1) != 1)
        _exit(72);
    close(ready_pipe[1]);
    if (!read_marker(release_pipe[0], 'G'))
        _exit(73);
    close(release_pipe[0]);
    _exit(0);
}

/* This dedicated single-threaded fixture owns all children. A consumed
 * pidfd wait is required for success, including the second-wait rejection.
 * The fallback below is cleanup only for the unexpected missing-fd case. */
static bool reap_owned(long child, int pidfd, bool expect_success) {
    if (pidfd < 0) {
        // Exceptional cleanup only: this process owns the direct child
        // returned by clone3. Never signal a numeric PID or report success.
        const struct timespec pause = {.tv_sec = 0, .tv_nsec = 10000000};
        for (unsigned attempt = 0; attempt < 600; ++attempt) {
            int status;
            pid_t result = waitpid((pid_t)child, &status, WNOHANG);
            if (result == (pid_t)child || (result < 0 && errno != EINTR))
                break;
            (void)nanosleep(&pause, NULL);
        }
        return false;
    }
    siginfo_t first = {0}, second = {0}, again = {0};
    bool observed = ready(pidfd) &&
        waitid(P_PIDFD, (id_t)pidfd, &first, WEXITED | WNOHANG | WNOWAIT) == 0 &&
        first.si_pid == (pid_t)child;
    if (!observed) {
        // A timeout is not successful reclamation. Attempt cleanup only
        // through the original pidfd for this exclusively owned child.
        (void)syscall(SYS_pidfd_send_signal, pidfd, SIGKILL, NULL, 0);
        if (!ready(pidfd))
            return false;
    }
    int result = waitid(P_PIDFD, (id_t)pidfd, &second, WEXITED | WNOHANG);
    bool consumed = result == 0 && second.si_pid == (pid_t)child;
    errno = 0;
    bool no_second = waitid(P_PIDFD, (id_t)pidfd, &again, WEXITED | WNOHANG) == -1 &&
                     errno == ECHILD;
    return observed && consumed && no_second &&
           first.si_code == second.si_code && first.si_status == second.si_status &&
           (!expect_success || (second.si_code == CLD_EXITED && second.si_status == 0));
}

static bool positive(int base, int group, const char *name) {
    int ready_pipe[2] = {-1, -1}, release_pipe[2] = {-1, -1};
    int pidfd = -1;
    long child = -1;
    bool ok = false;
    char expected[160], member[64];
    if (snprintf(expected, sizeof(expected), "0::/%s\n", name) >= (int)sizeof(expected))
        return false;
    if (!group_empty(group) || pipe2(ready_pipe, O_CLOEXEC) != 0 ||
        pipe2(release_pipe, O_CLOEXEC) != 0)
        goto done;
    child = create_in_group(group, &pidfd);
    if (child == 0)
        fixed_child(base, group, ready_pipe, release_pipe, expected);
    if (child < 0) {
        int error = errno;
        // clone3 can write the pidfd output slot before a later kernel
        // failure. No descriptor ownership is transferred on failure.
        pidfd = -1;
        fprintf(stderr, "atomic clone3 unavailable or denied (errno=%d); no fallback\n", error);
        goto done;
    }
    close(ready_pipe[1]);
    ready_pipe[1] = -1;
    close(release_pipe[0]);
    release_pipe[0] = -1;
    if (pidfd < 0)
        goto done;
    int flags = fcntl(pidfd, F_GETFD);
    siginfo_t live = {0};
    if (flags < 0 || !(flags & FD_CLOEXEC) || !read_marker(ready_pipe[0], 'R') ||
        snprintf(member, sizeof(member), "%ld\n", child) >= (int)sizeof(member) ||
        waitid(P_PIDFD, (id_t)pidfd, &live, WEXITED | WNOHANG | WNOWAIT) != 0 ||
        live.si_pid != 0 || !populated_is(group, true) || !members_are(group, member) ||
        !populated_is(group, true))
        goto done;
    ok = write(release_pipe[1], "G", 1) == 1;
done:
    /* Closing the gate also makes an incomplete child exit; no group kill. */
    for (size_t i = 0; i < 2; ++i) {
        if (ready_pipe[i] >= 0)
            close(ready_pipe[i]);
        if (release_pipe[i] >= 0)
            close(release_pipe[i]);
    }
    if (child > 0) {
        bool reclaimed = reap_owned(child, pidfd, ok);
        ok = ok && reclaimed;
    }
    if (pidfd >= 0)
        close(pidfd);
    return ok && group_empty(group);
}

static bool invalid_target_rejected(void) {
    /* Use our own non-cgroup descriptor, never a different cgroup. */
    int wrong = open("/dev/null", O_RDONLY | O_NOFOLLOW | O_CLOEXEC);
    if (wrong < 0)
        return false;
    int pidfd = -1;
    long child = create_in_group(wrong, &pidfd);
    int error = errno;
    if (child == 0)
        _exit(74);
    close(wrong);
    if (child > 0) {
        (void)reap_owned(child, pidfd, false);
        if (pidfd >= 0)
            close(pidfd);
        return false;
    }
    // On failure, the output slot may hold a number that was reserved
    // then released by the kernel. It is not an owned fd. In this
    // single-threaded fixture, confirm no descriptor was installed.
    bool no_fd = pidfd < 0;
    if (!no_fd) {
        errno = 0;
        no_fd = fcntl(pidfd, F_GETFD) == -1 && errno == EBADF;
    }
    /* Expected kernel rejection, not an unsupported-syscall fallback. */
    bool rejected = child == -1 && (error == EBADF || error == EINVAL || error == ENOTDIR);
    errno = 0;
    return rejected && no_fd && waitpid(-1, NULL, WNOHANG) == -1 && errno == ECHILD;
}

int main(int argc, char **argv) {
    char current[TEXT_LIMIT + 2], name[96];
    if (argc != 2 || strcmp(argv[1], "--run-delegated-fixture") != 0 ||
        geteuid() == 0 ||
        read_text_at(AT_FDCWD, "/proc/self/cgroup", current, sizeof(current)) != 0 ||
        strcmp(current, "0::/\n") != 0) {
        fprintf(stderr, "requires explicit non-root isolated delegated cgroup v2 fixture\n");
        return 2;
    }
    if (signal(SIGPIPE, SIG_IGN) == SIG_ERR)
        return 1;
    int base = open("/sys/fs/cgroup", O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
    struct statfs info;
    if (base < 0 || fstatfs(base, &info) != 0 || info.f_type != CGROUP2_SUPER_MAGIC) {
        if (base >= 0)
            close(base);
        return 1;
    }
    snprintf(name, sizeof(name), "operlith-j1-atomic-%ld", (long)getpid());
    if (mkdirat(base, name, 0700) != 0) {
        close(base);
        return 1;
    }
    int group = openat(base, name, O_PATH | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
    bool ok = group >= 0 && positive(base, group, name) && invalid_target_rejected();
    if (group >= 0) {
        ok = group_empty(group) && ok;
        close(group);
    }
    /* Only the group created above; no removal or signalling of unknown members. */
    if (unlinkat(base, name, AT_REMOVEDIR) != 0)
        ok = false;
    close(base);
    if (!ok) {
        fprintf(stderr, "ATOMIC_CGROUP_PROBE_FAIL\n");
        return 1;
    }
    puts("ATOMIC_CGROUP_PROBE_PASS first_observation=true original_pidfd=true consumed_wait=true empty_scope=true invalid_target_rejected=true fixture_only=true");
    return 0;
}
