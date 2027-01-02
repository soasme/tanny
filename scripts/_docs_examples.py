"""The runnable examples of the docs.

An example in markdown is a code fence with `file=PATH`, then, each in a
fence of its own with only blank lines between, the commands run on it and
the output each prints:

    ```python file=specs/hour_clock.py
    ...
    ```

    ```sh
    tanny check specs/hour_clock.py
    ```

    ```text
    PASS specs/hour_clock.py::hour_clock_model  12 states
    ```

Consecutive examples in different languages are one example with a tab for
each. `scripts/check_docs.py` runs every command and compares its output
with the fence; `--write` fills the fence in. The site shows them as tabs.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field

LANG_OF = {".py": "python", ".ts": "ts", ".tsx": "ts"}
FENCE_RE = re.compile(r"^(```|~~~)\s*(\w*)\s*(.*?)\s*$")


@dataclass
class Fence:
    lang: str
    attrs: str
    first: int  # line of the opening fence
    last: int  # line of the closing fence
    body: list[str]


@dataclass
class Run:
    command: str
    output: Fence | None  # None: the command prints nothing, no fence


@dataclass
class Group:
    """One file of one language, and the commands run on it."""

    file: str
    lang: str
    code: Fence
    runs: list[Run] = field(default_factory=list)


@dataclass
class Tabs:
    """The groups of one example, one for each language, in the lines first to last."""

    groups: list[Group]
    first: int
    last: int


def fences(lines: list[str]) -> list[Fence]:
    found: list[Fence] = []
    opened: tuple[str, str, str, int] | None = None
    for i, line in enumerate(lines):
        m = FENCE_RE.match(line)
        if not m:
            continue
        if opened is None:
            opened = (m.group(1), m.group(2), m.group(3), i)
        elif m.group(1) == opened[0] and not m.group(2) and not m.group(3):
            found.append(Fence(opened[1], opened[2], opened[3], i, lines[opened[3] + 1 : i]))
            opened = None
    return found


def examples(lines: list[str]) -> list[Tabs]:
    fs = fences(lines)
    groups: list[Group] = []
    i = 0
    while i < len(fs):
        m = re.fullmatch(r"file=(\S+)", fs[i].attrs)
        if not m:
            i += 1
            continue
        file = m.group(1)
        group = Group(file, LANG_OF[file[file.rindex(".") :]], fs[i])
        i += 1
        while i < len(fs) and fs[i].lang == "sh" and _adjacent(lines, fs[i - 1], fs[i]):
            command, i = "\n".join(fs[i].body), i + 1
            out = fs[i] if i < len(fs) and fs[i].lang == "text" and _adjacent(lines, fs[i - 1], fs[i]) else None
            group.runs.append(Run(command, out))
            i += out is not None
        groups.append(group)
    tabs: list[Tabs] = []
    for g in groups:
        t = tabs[-1] if tabs else None
        if t and _blank(lines, t.last + 1, g.code.first) and g.lang not in [x.lang for x in t.groups]:
            t.groups.append(g)
            t.last = _end(g)
        else:
            tabs.append(Tabs([g], g.code.first, _end(g)))
    return tabs


def _end(g: Group) -> int:
    return max([g.code.last] + [r.output.last for r in g.runs if r.output])


def _blank(lines: list[str], start: int, stop: int) -> bool:
    return all(not x.strip() for x in lines[start:stop])


def _adjacent(lines: list[str], a: Fence, b: Fence) -> bool:
    return _blank(lines, a.last + 1, b.first)
