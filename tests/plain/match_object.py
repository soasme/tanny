"""match/case referencing a module-level object's attribute and method.

Expected:
    PASS
"""


class Counter:
    LIMIT = 2

    def __init__(self) -> None:
        self.n = 0

    def bump(self) -> None:
        match self.n:
            case 0:
                self.n = 1
            case 1:
                self.n = 2
            case _:
                self.n = 0


c = Counter()


def tick():
    match c.n:
        case c.LIMIT:
            c.n = 0
        case _:
            c.bump()
    assert 0 <= c.n <= 2
