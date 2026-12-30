"""prime is of a step, not of a property over time.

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


if TYPE_CHECKING:
    from tanny import eventually, prime

    flips = eventually(prime(done))
