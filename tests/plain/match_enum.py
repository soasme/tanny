"""match/case over an Enum state machine with exhaustive arms.

Expected:
    PASS
"""

from enum import Enum


class Light(Enum):
    RED = 1
    GREEN = 2
    YELLOW = 3


light = Light.RED


def step():
    global light
    match light:
        case Light.RED:
            light = Light.GREEN
        case Light.GREEN:
            light = Light.YELLOW
        case Light.YELLOW:
            light = Light.RED
    assert light in (Light.RED, Light.GREEN, Light.YELLOW)
