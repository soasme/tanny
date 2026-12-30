"""Enum members defined with auto().

Expected:
    PASS
"""

from enum import Enum, auto
from typing import TYPE_CHECKING


class Phase(Enum):
    IDLE = auto()
    BUSY = auto()
    DONE = auto()


phase = Phase.IDLE


def advance():
    global phase
    if phase == Phase.IDLE:
        phase = Phase.BUSY
    elif phase == Phase.BUSY:
        phase = Phase.DONE
    else:
        phase = Phase.IDLE


if TYPE_CHECKING:
    from tanny import always

    valid = always(phase in (Phase.IDLE, Phase.BUSY, Phase.DONE))
