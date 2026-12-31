"""Mutating a mutable value captured by a match pattern is refused as possibly shared.

Expected:
    ERROR unsupported
"""

xs: list[int] = [1]


def mutate():
    match xs:
        case y:
            y.append(2)
