"""Singleton patterns match by identity: True does not match 1, while value 1 matches True.

Expected:
    PASS
"""

from typing import Literal

flag = 0


def check_int(x: Literal[0, 1]):
    global flag
    match x:
        case True:
            flag = 99
        case 1:
            flag = 1
        case _:
            flag = 0
    assert flag != 99


def check_bool(b: bool):
    global flag
    match b:
        case None:
            flag = 98
        case 1:
            flag = 1
        case False:
            flag = 0
    assert flag != 98
