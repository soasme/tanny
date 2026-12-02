"""Helpers that imported.py imports: no model of its own."""


def bump(x: int) -> int:
    return x + 1


def ordered(items: tuple[tuple[int, ...], ...]) -> tuple[tuple[int, ...], ...]:
    return tuple(sorted(items))
