"""A fair action that calls no library function is checked as before, in a
module that calls one in another action.

Expected:
    PASS

Library:
    os.path.exists -> False, True
"""

import os
from typing import TYPE_CHECKING

done = False
seen = False


def finish():
    global done
    done = True


def look():
    global seen
    seen = os.path.exists("flag")


if TYPE_CHECKING:
    from tanny import eventually, fair

    done_once = eventually(done)
    fair(finish)
