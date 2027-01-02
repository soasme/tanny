"""Fairness forces the step that changes state, so it would force a value the library need not give: refused.

Expected:
    ERROR unsupported

Library:
    os.path.exists -> False, True
"""

import os
from typing import TYPE_CHECKING

done = False


def finish():
    global done
    if os.path.exists("flag"):
        done = True


if TYPE_CHECKING:
    from tanny import eventually, fair

    done_once = eventually(done)
    fair(finish)
