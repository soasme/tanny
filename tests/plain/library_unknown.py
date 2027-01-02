"""A call whose effect and result are unknown is refused.

Expected:
    ERROR unsupported
"""

import shutil

found = False


def look():
    global found
    found = shutil.which("git") is not None
