"""Strong fairness makes a call enabled again and again.

Expected:
    PASS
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
    stays = eventually(always(done))
    swings = always(eventually(opened))
    fair(toggle)
    strong_fair(enter)
