"""A call to a library function that reads the world is any value of its result's type.

Expected:
    PASS

Library:
    os.path.exists -> False, True
"""

import os.path

ready = False


def probe():
    global ready
    ready = os.path.exists("flag")
