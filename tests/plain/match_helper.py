"""match/case inside a pure helper function.

Expected:
    PASS
"""


def _next(n: int) -> int:
    match n:
        case 0:
            return 1
        case 1:
            return 2
        case _:
            return 0


state = 0


def step(go: bool):
    global state
    if go:
        state = _next(state)
    assert state in (0, 1, 2)
