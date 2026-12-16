"""A filter that reads a parameter keeps what it keeps for each value of
it. Manyan 0.26.0 to 0.29.1 could keep the filter's value from the first
state, and gave PASS; 0.29.2 fixes it.

Expected:
    model: FAIL contract f
"""

from typing import Annotated

from temporal_typing import Ensures, Model


# p == 1 keeps [2]; p == 2 keeps [1], which fails x > 1
def f(p: int) -> Annotated[int, Ensures(lambda p, result: all(x > 1 for x in [x for x in [1, 2] if x != p]) or result >= 0)]:
    return -1


model = Model(f, domains={int: range(1, 3)})
