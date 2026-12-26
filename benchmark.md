# Benchmark

`make bench` measures and writes this; `make bench-check`, on the same
machine, fails on a verdict or state count that changed, or a time over
this one's by more than 25% and 0.05s. Re-measure at each release commit.

<!-- results -->

Measured on x86_64 Linux 6.8.0-31-generic, best of 5 runs, wall-clock seconds, one worker, each state count confirmed by TLC on Tanny's translation.

| spec | verdict | distinct states | Tanny |
|---|---|---:|---:|
| counters | PASS | 32768 | 2.49 |
| sort | PASS | 40 | 0.01 |
| store | PASS | 1495 | 0.07 |
| two_phase | PASS | 80440 | 3.75 |
| read:limits.py | read | - | 0.38 |
