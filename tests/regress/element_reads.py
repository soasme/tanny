"""Reading an element does not share the list it is read from: a swap, or a
kept element, leaves the list changeable in a loop. Tanny 0.14.0's refusal of
shared values first refused these.

Expected:
    model: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Model, State, spec


@spec(init=Init(lambda s: s.xs == (2, 1, 0) and s.done == False))
@dataclass
class Sort:
    xs: State[tuple[int, ...]]
    done: State[bool]

    def sort(self) -> Annotated[None, Action()]:
        if not self.done:
            out = list(self.xs)
            i = 1
            while i < len(out):
                j = i
                while j > 0 and out[j - 1] > out[j]:
                    out[j - 1], out[j] = out[j], out[j - 1]
                    j -= 1
                last = out[i]
                out.append(last)
                out.pop()
                i += 1
            assert out == [0, 1, 2]
            self.xs = tuple(out)
            self.done = True


model = Model(Sort, check_deadlock=False)
