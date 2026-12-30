"""Enum members used as attributes of a module-level object.

Expected:
    PASS
"""

from enum import Enum
from typing import TYPE_CHECKING


class State(Enum):
    OFF = 0
    ON = 1


class Lamp:
    def __init__(self):
        self.state = State.OFF

    def flip(self):
        self.state = State.ON if self.state == State.OFF else State.OFF


lamp = Lamp()


def toggle():
    lamp.flip()


if TYPE_CHECKING:
    from tanny import always

    valid = always(lamp.state in (State.OFF, State.ON))
