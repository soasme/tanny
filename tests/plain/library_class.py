"""A method of a class calls a library function the same way.

Expected:
    PASS

Library:
    os.path.exists -> False, True
"""

import os.path


class Door:
    def __init__(self):
        self.open = False

    def toggle(self):
        self.open = os.path.exists("door")
