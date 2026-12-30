"""The door does not stay shut.

Expected:
    FAIL property shut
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


if TYPE_CHECKING:
    from tanny import always, eventually, fair, leads_to, strong_fair

    shut = eventually(always(not opened))
    fair(toggle)
