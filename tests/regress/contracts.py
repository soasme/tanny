"""A contract's body returns: every assert in it holds, and it does not raise
(semantics.md §7). tanny once dropped both, and gave PASS.

Expected:
    asserting_model: FAIL assertion asserting
    raising_model: FAIL contract raising
    calling_model: FAIL assertion calling
"""

from typing import Annotated

from temporal_typing import Ensures, Model


def asserting(n: int) -> Annotated[int, Ensures(lambda n, result: result >= 0)]:
    assert n != 2
    return abs(n)


def raising(n: int) -> Annotated[int, Ensures(lambda n, result: result >= 0)]:
    if n == 2:
        raise ValueError(n)
    return abs(n)


def checked(n: int) -> int:
    assert n != 2
    return n


# an assert in a function the body calls is the contract's too
def calling(n: int) -> Annotated[int, Ensures(lambda n, result: result == n)]:
    return checked(n)


asserting_model = Model(asserting, domains={int: range(4)})
raising_model = Model(raising, domains={int: range(4)})
calling_model = Model(calling, domains={int: range(4)})
