# Benchmark

`make bench` measures; `make bench-check` (in `make check`) fails on a
verdict or state count that changed, or a time over this one's by more than 25% and 0.05s.
Re-measure here at each release commit.

<!-- results -->

Measured on arm64 Darwin 25.5.0, best of 3 runs, wall-clock seconds, one worker, each state count confirmed by TLC on tanny's translation.

| spec | verdict | distinct states | tanny |
|---|---|---:|---:|
| counters | PASS | 32768 | 0.93 |
| sort | PASS | 40 | 0.01 |
| store | PASS | 1495 | 0.03 |
| two_phase | PASS | 80440 | 0.61 |
| read:limits.py | read | - | 0.17 |
