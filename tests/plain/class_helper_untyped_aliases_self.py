"""A class helper without a return hint that aliases self.items is refused.

Expected:
    ERROR unsupported
"""


class Bag:
    def __init__(self) -> None:
        self.items: list[int] = []

    def _get(self):
        return self.items

    def add(self):
        if len(self.items) == 0:
            y = self._get()
            self.items.append(1)
            assert len(y) == 0
