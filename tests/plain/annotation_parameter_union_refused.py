"""A Where written inside Union on a parameter is not the parameter's own: refused, not skipped.

Expected:
    ERROR unsupported
"""

from typing import Annotated, Literal, Union

from temporal_typing import Where

n = 0


def step(who: Union[Annotated[Literal["a", "b", "c"], Where(lambda who: who != 'c')], None]):
    global n
    assert who != "c"
    n = 1 if n == 0 else 0
