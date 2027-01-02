"""One method that calls the library, called twice in one step, would share one choice.

Expected:
    ERROR unsupported

Library:
    os.path.exists -> False, True
"""
import os.path

class Box:
    def __init__(self):
        self.n = 0

    def bump(self):
        if os.path.exists("x"):
            self.n = (self.n + 1) % 4

box = Box()

def twice():
    box.bump()
    box.bump()

def reset():
    box.n = 0
