from pathlib import Path
import collections
import re
import statistics

root = Path(__file__).resolve().parent / "evidence"
log = (root / "native.log").read_text()
cleanup = (root / "cleanup.log").read_text()
modes = ["nested", "pidfd-only", "parent-exit", "race-before-release", "race-after-fork", "race-release"]
expected = collections.Counter({m: 5 for m in modes})
assert collections.Counter(re.findall(r"^(\S+): scope_removed=true$", log, re.M)) == expected
assert len(set(re.findall(r"^scope=(.+)$", log, re.M))) == 30
assert collections.Counter(re.findall(r"^(\S+): pre root=1 nested=2 populated=1 leader_waitable=false nonchild_wait=ECHILD$", log, re.M)) == expected
assert collections.Counter(re.findall(r"^(\S+): leader_reaped=true root=0 nested=2 populated=1$", log, re.M)) == {"pidfd-only":5,"parent-exit":5}
rows = re.findall(r"^(\S+): kill_write=ok populated=0 root=0 nested=0 direct_reaped=1 adopted_reaped=(\d+) drain_us=(\d+) ECHILD=true$", log, re.M)
assert collections.Counter(r[0] for r in rows) == expected
for mode, adopted, _ in rows:
    assert 2 <= int(adopted) <= 18
    if mode == "race-after-fork":
        assert int(adopted) >= 3
    elif mode != "race-release":
        assert int(adopted) == 2
assert "native_exit=0" in cleanup and "populated 0" in cleanup and "dedicated_parent_removed=0" in cleanup
times = [int(r[2]) for r in rows]
print("record validation: PASS")
print(f"native cases: {len(rows)}; scopes removed: {sum(expected.values())}")
for mode in modes:
    print(mode, "5/5; adopted:", [int(r[1]) for r in rows if r[0] == mode])
print("direct reaped:", len(rows), "adopted reaped:", sum(int(r[1]) for r in rows))
print("drain_us min / median / max:", min(times), statistics.median(times), max(times))
