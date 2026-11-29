"""Insertion sort, a contract over every list of up to three values in 0..2.

Expected:
    model: PASS
"""

from typing import Annotated

from temporal_typing import Ensures, Model, Where

Ints = Annotated[tuple[int, ...], Where(lambda xs: len(xs) <= 3)]


def insertion_sort(xs: Ints) -> Annotated[tuple[int, ...], Ensures(lambda xs, result: result == tuple(sorted(xs)))]:
    out = list(xs)
    i = 1
    while i < len(out):
        j = i
        while j > 0 and out[j - 1] > out[j]:
            out[j - 1], out[j] = out[j], out[j - 1]
            j -= 1
        i += 1
    return tuple(out)


# every tuple of up to three values in 0..2: 40. With more than 64,
# Manyan 0.19.1 takes minutes (docs/upstream/manyan-cliff.md)
model = Model(insertion_sort, domains={Ints: [
    (), (0,), (1,), (2,), (0, 0), (0, 1), (0, 2), (1, 0),
    (1, 1), (1, 2), (2, 0), (2, 1), (2, 2), (0, 0, 0), (0, 0, 1), (0, 0, 2),
    (0, 1, 0), (0, 1, 1), (0, 1, 2), (0, 2, 0), (0, 2, 1), (0, 2, 2), (1, 0, 0), (1, 0, 1),
    (1, 0, 2), (1, 1, 0), (1, 1, 1), (1, 1, 2), (1, 2, 0), (1, 2, 1), (1, 2, 2), (2, 0, 0),
    (2, 0, 1), (2, 0, 2), (2, 1, 0), (2, 1, 1), (2, 1, 2), (2, 2, 0), (2, 2, 1), (2, 2, 2),
]})
