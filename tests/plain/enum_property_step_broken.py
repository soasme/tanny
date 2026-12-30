"""A step property with prime() on an Enum variable catches a transition.

Expected:
    FAIL action-invariant stays_red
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
    from tanny import always, prime

    stays_red = always(prime(light) == light)
