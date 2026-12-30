"""IntEnum subclasses are refused as ERROR unsupported.

Expected:
    ERROR unsupported
"""

from enum import IntEnum


class Code(IntEnum):
    OK = 0
    ERR = 1


code = Code.OK


def step():
    global code
    code = Code.ERR
