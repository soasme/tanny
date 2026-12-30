"""Enum members as state values with ==, !=, is, is not, and properties.

Expected:
    PASS
"""

from enum import Enum
from typing import TYPE_CHECKING


class Light(Enum):
    RED = 1
    GREEN = 2


light = Light.RED


def step():
    global light
    if light is Light.RED:
        light = Light.GREEN
    elif light == Light.GREEN:
        light = Light.RED
    assert light is not None
    assert light


if TYPE_CHECKING:
    from tanny import always

    valid = always(light in (Light.RED, Light.GREEN))
