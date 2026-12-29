"""Every way a body comes to hold a list twice, then changes it and reads
the other holder. Python shares the list and tanny copies it, so each case
must agree with Python or be refused.

    python3 tests/sharing.py            # count the cases
    python3 tests/sharing.py NAME       # print one

`fuzz.py sharing` judges each by `python`: the actions run in turn on one
object. The reference cannot judge these, as it copies each field of the
state between steps.
"""

from __future__ import annotations

import re
import sys
from collections.abc import Iterator

# where the list comes from: what names it, and the statement that makes it
SOURCES = {"state": ("self.xs", "pass"), "local": ("zs", "zs = [1]"), "constant": ("K", "pass"), "property": ("self.view", "pass"),
           "method": ("self.get()", "pass")}
# a property or method gives a variable: the change is made to that
GIVES = {"self.view": "self.xs", "self.get()": "self.xs"}
# a list of lists, `rows` being [[1]]: how it comes to be held again, what
# names it then, and how an item of it changes
NESTED = {
    "name": ("g = self.rows", "g"),
    "list": ("g = list(self.rows)", "g"),
    "copy": ("g = self.rows.copy()", "g"),
    "slice": ("g = self.rows[:]", "g"),
    "sum": ("g = self.rows + []", "g"),
    "comprehension": ("g = [r for r in self.rows]", "g"),
    "field": ("self.other = self.rows", "self.other"),
    "field list": ("self.other = list(self.rows)", "self.other"),
    "loop": ("for g in [self.rows]:\n    pass", "g"),
}
ITEMS = {"augmented": "self.rows[0] += [9]", "assigned": "self.rows[0] = self.rows[0] + [9]", "appended": "self.rows.append([9])"}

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


def dicts(steps: list[list[str]]) -> str:
    """As `spec`, with a dict of lists and a set to hold."""
    return spec(steps).replace("    n: State[int]\n", "    n: State[int]\n    d: State[dict[int, list[int]]]\n    "
                               "e: State[dict[int, int]]\n    u: State[set[int]]\n    v: State[set[int]]\n").replace(
        "s.n == 0))", "s.n == 0 and s.d == {} and s.e == {0: 0} and s.u == {1} and s.v == set()))")


# holding through extend, update and an indexed display: the statements, what
# names it then, and what it holds
MORE = {
    "extended": (["self.rows.extend([{s}])"], "self.rows[0]"),
    "extended local": (["g = []", "g.extend([{s}])"], "g[0]"),
    "extended tuple": (["self.rows.extend(({s}, [0]))"], "self.rows[0]"),
    "updated": (["self.d.update({{1: {s}}})"], "self.d[1]"),
    "updated local": (["g = {{}}", "g.update({{1: {s}}})"], "g[1]"),
    "stored in dict": (["self.d[1] = {s}"], "self.d[1]"),
    "indexed": (["h = [{s}, [0]][0]"], "h"),
    "indexed dict": (["h = {{1: {s}}}[1]"], "h"),
    "indexed field": (["self.ys = [{s}][0]"], "self.ys"),
    "both fields": (["self.ys, self.rows = {s}, [{s}]"], "self.ys"),
    "twice": (["self.xs, self.ys = {s}, {s}"], "self.ys"),
    "got": (["h = {{1: {s}}}.get(1, [0])"], "h"),
}
# a dict or set held twice: the statements, the change to the first, and the
# read of the second
OTHER = {
    "dict": (["g = self.e"], "self.e[0] = 9", "g == {0: 0}"),
    "dict field": (["g = self.e", "self.d = {}"], "del self.e[0]", "g == {0: 0}"),
    "local dict": (["z = {0: 0}", "self.e = z"], "self.e.pop(0)", "z == {0: 0}"),
    "set": (["g = self.u"], "self.u.add(9)", "g == {1}"),
    "set field": (["self.v = self.u"], "self.u.discard(1)", "self.v == {1}"),
    "local set": (["z = {1}", "self.u = z"], "self.u.update({9})", "z == {1}"),
}


def spec(steps: list[list[str]], rows: str = "[]") -> str:
    body = "".join(
        f"    def step{i}(self) -> Annotated[None, Action()]:\n        if self.n == {i}:\n"
        + "".join(f"            {x}\n" for x in [*lines, f"self.n = {i + 1}"])
        for i, lines in enumerate(steps)
    )
    return f"""from typing import Annotated

from temporal_typing import Action, Init, Model, Pure, State, spec

K: list[int] = [1]


@spec(init=Init(lambda s: s.xs == [1] and s.ys == [] and s.rows == {rows} and s.other == [] and s.n == 0))
class S:
    xs: State[list[int]]
    ys: State[list[int]]
    rows: State[list[list[int]]]
    other: State[list[list[int]]]
    n: State[int]

    @property
    def view(self) -> Pure[list[int]]:
        return self.xs

    def get(self) -> Pure[list[int]]:
        return self.xs

{body}

model = Model(S, check_deadlock=False)
"""


def cases() -> Iterator[tuple[str, str]]:
    """Each case, by a name that says what it is."""
    for how, (hold, g) in NESTED.items():
        for change, c in ITEMS.items():
            read = f"assert {g}[0] == [1] and len({g}) == 1"
            yield f"nested, {how}, item {change}", spec([[*hold.split("\n"), c, read]], "[[1]]")
    for how, loop in {"name": "row", "copied": "row"}.items():
        rows = "self.rows" if how == "name" else "list(self.rows)"
        for change, c in ITEMS.items():
            yield f"nested, row of {how}, item {change}", spec([[f"for {loop} in {rows}:", "    pass", c, f"assert {loop} == [1]"]], "[[1]]")
    for how, (hold, change, read) in OTHER.items():
        yield f"{how}, same step", dicts([[*hold, change, f"assert {read}"]])
        if not how.startswith("local") and "field" in how:
            yield f"{how}, next step", dicts([hold[1:] or hold, [change, f"assert {read}"]])
    for source, (s, made) in SOURCES.items():
        for how, (hold, h) in MORE.items():
            held = [made, *[x.format(s=s) for x in hold]]
            for change, c in CHANGES.items():
                then = [c.format(x=GIVES.get(s, s)), f"assert {h} == [1]"]
                yield f"{source}, {how}, {change} the source", dicts([held + then])
                if h.startswith("self.") and source == "state":
                    yield f"{source}, {how}, {change} the source, next step", dicts([held, then])
        for how, (hold, h) in HOLDS.items():
            held = [made, *[x.format(s=s) for x in hold]]
            for change, c in CHANGES.items():
                for side, (x, other) in {"source": (s, h), "holder": (h, s)}.items():
                    then = [c.format(x=GIVES.get(x, x)), f"assert {other} == [1]"]
                    name = f"{source}, {how}, {change} the {side}"
                    yield name, spec([held + then])
                    # a later step holds only what the state does
                    if how in FIELDS and source == "state":
                        yield name + ", next step", spec([held, then])
        # a loop's target holds an element, or the loop reads the list it changes
        for change, c in CHANGES.items():
            x = GIVES.get(s, s)
            yield f"{source}, loop target, {change} the source", spec(
                [[made, f"for h in [{s}]:", "    " + c.format(x=x), "    assert h == [1]"]])
            for over, it in {"it": s, "or": f"{s} or [0]", "conditional": f"{s} if self.n == 0 else []"}.items():
                yield f"{source}, iterating {over}, {change}", spec(
                    [[made, "t = 0", f"for v in {it}:", "    t += 1", "    if t < 3:", "        " + c.format(x=x), "assert t == 1"]])
            yield f"{source}, held by a later turn, {change}", spec(
                [[made, "h = [1]", "for i in (0, 1):", "    " + c.format(x=x), f"    h = {s}", "assert h == [1]"]])

def python(src: str) -> str:
    """PASS, or FAIL where an assertion of the case fails in Python."""
    names: dict[str, object] = {}
    exec(src, names)
    obj = object.__new__(names["S"])
    rows = [[1]] if "s.rows == [[1]]" in src else []
    obj.__dict__.update(xs=[1], ys=[], rows=rows, other=[], n=0, d={}, e={0: 0}, u={1}, v=set())
    try:
        for i in range(len(re.findall(r"def step\d", src))):
            getattr(obj, f"step{i}")()
    except AssertionError:
        return "FAIL"
    return "PASS"


if __name__ == "__main__":
    all_cases = dict(cases())
    if len(sys.argv) > 1:
        print(all_cases[sys.argv[1]])
    else:
        print(len(all_cases), "cases")
