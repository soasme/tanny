# Manyan: a recursive operator's 65th call can cost a thousand times its 64th

`Cliff.tla` here, with `Cliff.cfg`: two recursive operators, one calling the
other, over records, called from `Init` for each value of a set.

| distinct states | Manyan 0.19.1 | Manyan 0.20.1 | TLC 1.8.0 |
| ---: | ---: | ---: | ---: |
| 64 | 0.02 s | 0.01 s | 0.5 s |
| 65 | 20 to 29 s | 42 s | 0.5 s |

Filed as soasme/manyan#43.

With all 121 tuples of up to four values in 0..2, Manyan grows past 540 MB
and is killed; TLC takes 1.3 s.

Where: `memo_call` in `manyan.c` keeps a recursive operator's calls, and
after 64 calls with an argument that is no scalar (`++d->unkept == 64`)
stops doing so for that operator (`d->memo = 2`). From then on its calls
take the call-by-name path, where the record bound by `LET w == w_` is, it
seems, evaluated again at each read: a recursion in a recursion becomes
exponential. TLC evaluates a `LET` once.

What Tanny meets it with: a body with a loop in a loop (`while` in `while`,
`for` in `while`), checked for more than 64 argument values or states, as
`bench/sort.py` was with 364 tuples. Tanny's bench stays under the cliff.
