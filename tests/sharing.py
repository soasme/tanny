"""Every way a body comes to hold a list twice, then changes it and reads
the other holder. Python shares the list and tanny copies it, so each case
must agree with Python or be refused.

    python3 tests/sharing.py            # count the cases
    python3 tests/sharing.py NAME       # print one

`fuzz.py sharing` judges each as `diff` does.
"""

from __future__ import annotations

import sys
from collections.abc import Iterator

# where the list comes from: what names it, and the statement that makes it
SOURCES = {"state": ("self.xs", "pass"), "local": ("zs", "zs = [1]"), "constant": ("K", "pass")}

# how it comes to be held again: the statements, and what names it then
HOLDS = {
    "name": (["h = {s}"], "h"),
    "annotated": (["h: list[int] = {s}"], "h"),
    "tuple": (["h, k = {s}, [0]"], "h"),
    "or": (["h = {s} or [0]"], "h"),
    "conditional": (["h = {s} if len({s}) else [0]"], "h"),
    "display": (["g = [{s}]"], "g[0]"),
    "comprehension": (["g = [{s} for i in (1,)]"], "g[0]"),
    "appended": (["g = []", "g.append({s})"], "g[0]"),
    "copy": (["h = list({s})"], "h"),
    "field": (["self.ys = {s}"], "self.ys"),
    "annotated field": (["self.ys: list[int] = {s}"], "self.ys"),
    "tuple fields": (["self.ys, self.n = {s}, self.n"], "self.ys"),
    "swapped fields": (["self.ys, self.xs = {s}, self.xs"], "self.ys"),
    "field copy": (["self.ys = list({s})"], "self.ys"),
    "item of state": (["self.rows.append({s})"], "self.rows[0]"),
    "item assigned": (["self.rows = [[0]]", "self.rows[0] = {s}"], "self.rows[0]"),
    "display field": (["self.rows = [{s}]"], "self.rows[0]"),
    "through a local": (["h = {s}", "self.ys = h"], "self.ys"),
    "itself": (["self.xs = self.xs", "h = {s}"], "h"),
    "combined": (["h = list(set({s}).union([]))"], "h"),
}
CHANGES = {"append": "{x}.append(9)", "extend": "{x} += [9]", "item": "{x}[0] = 9", "pop": "{x}.pop()", "clear": "{x}.clear()"}

# the steps after the one that holds: in the same step, or the next
FIELDS = ("field", "annotated field", "tuple fields", "swapped fields", "item of state", "item assigned", "display field",
          "through a local")


def spec(steps: list[list[str]]) -> str:
    body = "".join(
        f"        {'if' if i == 0 else 'elif'} self.n == {i}:\n" + "".join(f"            {x}\n" for x in [*lines, f"self.n = {i + 1}"])
        for i, lines in enumerate(steps)
    )
    return f"""from typing import Annotated

from temporal_typing import Action, Init, Model, State, spec

K: list[int] = [1]


@spec(init=Init(lambda s: s.xs == [1] and s.ys == [] and s.rows == [] and s.n == 0))
class S:
    xs: State[list[int]]
    ys: State[list[int]]
    rows: State[list[list[int]]]
    n: State[int]

    def step(self) -> Annotated[None, Action()]:
{body}

model = Model(S, check_deadlock=False)
"""


def cases() -> Iterator[tuple[str, str]]:
    """Each case, by a name that says what it is."""
    for source, (s, made) in SOURCES.items():
        for how, (hold, h) in HOLDS.items():
            held = [made, *[x.format(s=s) for x in hold]]
            for change, c in CHANGES.items():
                for side, (x, other) in {"source": (s, h), "holder": (h, s)}.items():
                    then = [c.format(x=x), f"assert {other} == [1]"]
                    name = f"{source}, {how}, {change} the {side}"
                    yield name, spec([held + then])
                    # a later step holds only what the state does
                    if how in FIELDS and source == "state":
                        yield name + ", next step", spec([held, then])
        # a loop's target holds an element, or the loop reads the list it changes
        for change, c in CHANGES.items():
            yield f"{source}, loop target, {change} the source", spec(
                [[made, f"for h in [{s}]:", "    " + c.format(x=s), "    assert h == [1]"]])
            yield f"{source}, iterated, {change}", spec(
                [[made, "t = 0", f"for v in {s}:", "    t += 1", "    if t < 3:", "        " + c.format(x=s), "assert t == 1"]])
            yield f"{source}, held by a later turn, {change}", spec(
                [[made, "h = [1]", "for i in (0, 1):", "    " + c.format(x=s), f"    h = {s}", "assert h == [1]"]])


if __name__ == "__main__":
    all_cases = dict(cases())
    if len(sys.argv) > 1:
        print(all_cases[sys.argv[1]])
    else:
        print(len(all_cases), "cases")
