"""A stub may not take a list: a call may change it.

Expected:
    ERROR unsupported
"""

import json
from typing import TYPE_CHECKING, Annotated

xs: list[int] = []
ok = False


def step():
    global ok
    ok = json.dumps(xs) == ""
    xs.append(1)


if TYPE_CHECKING:
    from tanny import Opaque

    def dumps(xs: list[int]) -> Annotated[bool, Opaque(json.dumps)]: ...
