"""Liveness property over a match/case Enum state machine with fairness.

Expected:
    PASS
"""

from enum import Enum
from typing import TYPE_CHECKING


class Phase(Enum):
    IDLE = 1
    RUN = 2
    DONE = 3


phase = Phase.IDLE


def advance():
    global phase
    match phase:
        case Phase.IDLE:
            phase = Phase.RUN
        case Phase.RUN:
            phase = Phase.DONE
        case Phase.DONE:
            phase = Phase.IDLE


if TYPE_CHECKING:
    from tanny import eventually, fair, leads_to

    reaches_done = leads_to(phase == Phase.IDLE, phase == Phase.DONE)
    starts = eventually(phase == Phase.RUN)
    fair(advance)
