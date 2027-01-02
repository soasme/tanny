"""A result that may be None, and an enum-free union, are values to choose from.

Expected:
    PASS

Library:
    os.environ.get -> None, "on", "off"
"""

import os
from typing import TYPE_CHECKING, Annotated, Literal

mode = "none"


def read():
    global mode
    value = os.environ.get("MODE")
    if value is None:
        mode = "none"
    elif value == "on":
        mode = "on"
    else:
        mode = "off"


if TYPE_CHECKING:
    from tanny import Opaque

    def get(name: str) -> Annotated[Literal["on", "off"] | None, Opaque(os.environ.get)]: ...
