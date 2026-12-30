"""enter is enabled off and on, so weak fairness does not make it.

Expected:
    FAIL property entered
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

    entered = eventually(done)
    fair(toggle)
    fair(enter)
