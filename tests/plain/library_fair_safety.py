"""Under safety alone, with no fairness, the same call is read as any value.

Expected:
    FAIL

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
    from tanny import always

    never_done = always(not done)
