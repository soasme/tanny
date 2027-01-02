"""A Modifies written inside Union is not the return type's own: refused, not skipped.

Expected:
    ERROR unsupported
"""

from typing import Annotated, Union

from temporal_typing import Modifies

n = 1


def step() -> Union[Annotated[None, Modifies()], None]:
    global n
    if n < 3:
        n += 1
