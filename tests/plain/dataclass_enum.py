"""A @dataclass with an Enum field.

Expected:
    PASS
"""

from dataclasses import dataclass
from enum import Enum
from typing import TYPE_CHECKING


class Light(Enum):
    RED = 1
    GREEN = 2


@dataclass(frozen=True)
class Signal:
    light: Light = Light.RED


sig = Signal()


def flip():
    global sig
    sig = Signal(Light.GREEN if sig.light == Light.RED else Light.RED)


if TYPE_CHECKING:
    from tanny import always

    valid = always(sig.light in (Light.RED, Light.GREEN))
