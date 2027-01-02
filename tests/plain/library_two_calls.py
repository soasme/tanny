"""Each call is a choice of its own: two calls in one step may differ.

Expected:
    PASS

Library:
    os.path.exists -> False, True
"""

import os.path

differ = False


def probe():
    global differ
    differ = os.path.exists("a") != os.path.exists("b")
