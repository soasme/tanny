"""A state invariant comparing an Enum variable catches a violation.

Expected:
    FAIL invariant not_green
"""

from enum import Enum
from typing import TYPE_CHECKING


class Light(Enum):
    RED = 1
    GREEN = 2


light = Light.RED


def toggle():
    global light
    light = Light.GREEN if light == Light.RED else Light.RED


if TYPE_CHECKING:
    from tanny import always

    not_green = always(light != Light.GREEN)
