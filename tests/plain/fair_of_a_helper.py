"""Fairness is of an action.

Expected:
    ERROR unsupported
"""

from typing import TYPE_CHECKING

opened = False
done = False


def toggle():
    global opened
    opened = not opened


def enter():
    global done
    if opened:
        done = True


def _knock():
    pass


if TYPE_CHECKING:
    from tanny import always, eventually, fair, leads_to, strong_fair

    entered = eventually(done)
    fair(_knock)
