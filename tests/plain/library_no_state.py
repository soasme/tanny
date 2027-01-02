"""A module with no state has the call's result as its only choice: the value that fails is found.

Expected:
    FAIL

Library:
    os.path.exists -> False, True
"""

import os.path


def look():
    assert not os.path.exists("flag")
