# Rust/Linux cgroup v2 process-tree recovery lab

Independent fixed-fixture experiment; this snapshot does not modify application source or CI gates.
The tested kernel was Linux 6.12.119-fly (x86_64); Rust 1.100.1; libc 0.2.191.
This is not a production launcher, a sandbox for hostile workloads, or a universal proof.

## Model tests (no process termination)

```bash
cargo test --locked --offline
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo build --locked --offline
```

Use normal online Cargo for dependency retrieval if the lockfile dependency is not cached.
Model tests include all 64 Boolean evidence combinations, malformed events, local vs recursive occupancy, three modeled cancellation orderings, and custody loss. The cancellation model assumes successful recursive kernel kill; it cannot independently establish kernel behavior.

## Native execution (Linux only)

Requirements: cgroup v2 domain subtree, kernel supporting cgroup.kill and P_PIDFD, a non-root user, an explicitly delegated **exclusive experimental parent** and permission to migrate fixture children. Never pass a production cgroup, shared service group, or the hierarchy root. Do not run an untrusted process concurrently under this delegation. The executable creates fresh child scopes/nested per case, prints each path, kills only those scopes or the verified original fixture leader, and removes them bottom-up. It rejects root execution. The supervisor is a dedicated child subreaper, outside the per-case kill scope.

From a dedicated shell already placed inside the experimental parent (by the environment administrator):
```bash
cargo build --locked --offline
cat /proc/self/cgroup
./target/debug/cgroup-tree-lab /sys/fs/cgroup/YOUR_EXCLUSIVE_EXPERIMENTAL_PARENT 5
```

Do not copy the placeholder literally. For this run, a fresh private parent was created below an existing empty test delegation. Only a fresh supervisor shell was migrated across the delegation boundary by the existing administrative mechanism; the Rust execution ran as uid 1001. No chmod/chown or changes to controllers, production permissions, services, or CI gates were performed. After the supervisor exited, the outer shell checked populated 0 and removed the fresh experimental parent. The original delegation was not removed.

The native binary accepts 1–30 rounds. Six cases per round:
- nested: root leader, nested branch and leaf; recursive kill.
- pidfd-only: terminate and wait on original leader, assert both descendants remain, then recursive kill.
- parent-exit: parent exits naturally; same counterexample and recursive kill.
- race-before-release: cancel before branch's bounded fork loop is released.
- race-after-fork: release branch, wait for first fork acknowledgement, then cancel.
- race-release: release and immediately cancel; scheduling may choose cancellation first.

Readiness uses atomically renamed marker files, each fixture is finite (12 seconds idle; control waits bounded at 4 seconds). After successful kill the harness checks recursive populated 0, root and nested cgroup.procs, original pidfd waitid exit status and ECHILD after reap, then waitpid(-1) for the exclusively adopted children until ECHILD. This is intentionally single-threaded before fork. There is no general external admission API; no external migration is tested. On failure no success is reported; cleanup is best effort and residual scope paths are printed. If cleanup is blocked, investigate the private scope only; never kill the parent or arbitrary PIDs.

## Repository integration

The submitted Cargo.toml adds only an empty `[workspace]` declaration so this lab can be built independently of the parent application workspace. The original native evidence is preserved unchanged. `evidence/submission-checks.log` records a fresh offline model test, formatting check, strict Clippy and build for this manifest; no additional native run was performed. The original Cargo.lock and Rust sources are byte-identical to the native-tested versions.

## Evidence
- evidence/local-preflight.txt: initial environment unavailable for native testing.
- evidence/build.log: final successful offline build/test/Clippy and tested source hashes.
- evidence/native.log: actual Sprite output with 30 scope results.
- evidence/cleanup.log: final exit status and dedicated-parent removal.
- evidence/summary.txt: mechanically calculated results; not independent kernel measurements.
- verify_evidence.py: checks recorded result completeness, not kernel behavior.

The race-release cases do not prove kernel fork/kill overlap: no additional fork was observed in those trials. The race-after-fork cases prove an already growing process tree was drained, not the exact kernel linearization point. Fixture identity is based on the fresh exclusive directory, known helper behavior and verified membership; the code uses paths, not pinned directory FDs. It is unsuitable for hostile migration or path replacement. No arbitrary-workload, PID namespace, D-state timeout, threaded cgroup, crash recovery or production authorization guarantee is claimed.

- `evidence/submission-checks.log`: packaging-only manifest verification; not a second native run.
