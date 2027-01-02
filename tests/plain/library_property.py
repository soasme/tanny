"""A property is checked of every value the call may give.

Expected:
    FAIL invariant

Library:
    os.path.exists -> False, True
"""

import os.path
from typing import TYPE_CHECKING

ready = False


def probe():
    global ready
    ready = os.path.exists("flag")


if TYPE_CHECKING:
    from tanny import always

    never_ready = always(not ready)
