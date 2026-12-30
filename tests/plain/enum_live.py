"""Enum state with eventually, leads_to, and fairness of an Enum argument.

Expected:
    PASS
"""

from enum import Enum
from typing import TYPE_CHECKING


class Light(Enum):
    RED = 1
    GREEN = 2


light = Light.RED


def paint(c: Light):
    global light
    light = c


if TYPE_CHECKING:
    from tanny import eventually, fair, leads_to

    turns_green = eventually(light == Light.GREEN)
    cycles = leads_to(light == Light.RED, light == Light.GREEN)
    fair(paint(Light.GREEN))
