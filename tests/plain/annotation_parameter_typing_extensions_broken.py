"""A Where written from typing_extensions on a parameter lets the call with c be made, and the assert fails.

Expected:
    FAIL
"""

from typing import Literal
from typing_extensions import Annotated

from temporal_typing import Where

n = 0


def step(who: Annotated[Literal["a", "b", "c"], Where(lambda who: True)]):
    global n
    assert who != "c"
    n = 1 if n == 0 else 0
