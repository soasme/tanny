"""An Enum is a parameter and a state.

Expected:
    PASS
"""

from enum import Enum


class Light(Enum):
    RED = 1
    GREEN = 2


light = Light.RED
count = 0


def switch(to: Light):
    global light, count
    if to == light or count == 3:
        return
    light = to
    count += 1
    assert count <= 3
