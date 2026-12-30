"""A data-holder class with only __init__ used as a module object.

Expected:
    PASS
"""

from typing import TYPE_CHECKING


class State:
    def __init__(self):
        self.n = 0


state = State()


def toggle():
    state.n = 1 - state.n


if TYPE_CHECKING:
    from tanny import always

    valid = always(state.n in (0, 1))
