"""Documentation pages of the Tanny site.

The Get Started pages are written here; the rest are sections of docs/*.md,
so the site and the markdown on GitHub never drift apart.
"""

from __future__ import annotations

import html
import posixpath
import re
from pathlib import Path

import markdown
from _docs_examples import Tabs, examples

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "docs"
REPO = "https://github.com/soasme/tanny"
TT = "https://temporal-typing.julin.ai"


def _code(lang: str, source: str, *, title: str = "") -> str:
    """Emit a fenced code placeholder rendered with syntax highlighting and Copy button."""
    attrs = f' data-lang="{html.escape(lang)}"'
    if title:
        attrs += f' data-title="{html.escape(title)}"'
    return f'<pre class="code-block"{attrs}><code>{html.escape(source.strip())}</code></pre>'


def _tabs(t: Tabs) -> str:
    """An example as one block with a tab for each language, each with its code and what its commands print."""
    blocks = []
    for g in t.groups:
        run = "\n".join(f"$ {r.command}" + "".join("\n" + x for x in (r.output.body if r.output else [])) for r in g.runs)
        code = html.escape("\n".join(g.code.body))
        blocks.append(f'<pre class="code-block" data-lang="{g.lang}" data-title="{html.escape(g.file)}" data-run="{html.escape(run)}"><code>{code}</code></pre>')
    return '<div class="code-tabs">' + "".join(blocks) + "</div>"


def _admonition(kind: str, title: str, body_html: str) -> str:
    return (
        f'<div class="admonition {kind}">'
        f'<div class="admonition-title">{html.escape(title)}</div>'
        f'<div class="admonition-body">{body_html}</div>'
        f"</div>"
    )


# ---------------------------------------------------------------------------
# Pages read from docs/*.md: (slug, title, section, tab, description, file, heading).
# A heading takes that ## section of the file; None takes the whole file.

MD_PAGES = [
    ("get-started/install", "Installation", "Get Started", "get-started",
     "Install Tanny from PyPI with uv or pip, or build it from source with Rust and a C11 compiler.",
     "manual.md", "Installation"),
    ("manual/commands", "Commands", "Manual", "manual",
     "tanny check, translate, mutate and the other commands: their arguments, options and examples, for Python and TypeScript.",
     "manual.md", "Commands"),
    ("manual/discovery", "Files & Imports", "Manual", "manual",
     "How Tanny finds Python and TypeScript files, models and the modules they import, without executing them.",
     "manual.md", "File Discovery and Import Resolution"),
    ("manual/verdicts", "Verdicts", "Manual", "manual",
     "PASS, FAIL and ERROR: what each verdict means, its failure kinds, and how traces read.",
     "manual.md", "Verdicts"),
    ("manual/diagnostics", "Diagnostics", "Manual", "manual",
     "The diagnostic codes Tanny reports for a specification it cannot check, and their locations.",
     "manual.md", "Diagnostics"),
    ("manual/json", "JSON Output", "Manual", "manual",
     "The schema of tanny check --json and tanny translate --json.",
     "manual.md", "JSON Output"),
    ("manual/exit-codes", "Exit Codes", "Manual", "manual",
     "The exit codes of each tanny command.",
     "manual.md", "Exit Codes"),
    ("manual/ci", "CI Integration", "Manual", "manual",
     "Run Tanny in GitHub Actions and other CI pipelines.",
     "manual.md", "CI Integration"),
    ("internals/architecture", "Architecture", "Internals", "internals",
     "Tanny's crates, its Python and TypeScript pipelines, the translation to TLA⁺, and how it checks in process with Manyan.",
     "architecture.md", None),
    ("internals/testing", "Testing", "Internals", "internals",
     "Each layer of Tanny's test harness: conformance, the Python oracle, coverage, TLA⁺ models and benchmarks, and which of them reach TypeScript.",
     "testing.md", None),
    ("internals/trust", "What a PASS Trusts", "Internals", "internals",
     "Each part a PASS passes through, for Python and for TypeScript, what checks it independently, and what no check covers.",
     "trust.md", None),
    ("benchmarks", "Benchmarks", "Reference", "get-started",
     "Tanny's checking time on the specs in bench/, measured by make bench, each state count confirmed by TLC.",
     "benchmark.md", None),
    ("roadmap", "Roadmap", "Reference", "get-started",
     "Where Tanny is going: checking plain code, a small property API, more checker features, wider language coverage, and proofs.",
     "roadmap.md", None),
    ("changelog", "Changelog", "Reference", "get-started",
     "Release history for Tanny.",
     "../CHANGELOG.md", None),
]

FENCE_RE = re.compile(r"^(```|~~~)")
HEAD_RE = re.compile(r"^(#{1,6})\s+(.+?)\s*#*\s*$")
LANGS = {
    "sh": "bash",
    "shell": "bash",
    "console": "bash",
    "bash": "bash",
    "python": "python",
    "py": "python",
    "ts": "typescript",
    "typescript": "typescript",
    "tla": "tla",
}


def _anchor(text: str, seen: dict[str, int]) -> str:
    """GitHub's anchor of a heading: lowercase, punctuation dropped, spaces dashes."""
    plain = re.sub(r"[`*_]|\[([^\]]*)\]\([^)]*\)", r"\1", text)
    s = re.sub(r"[^\w\- ]", "", plain.lower()).replace(" ", "-")
    n = seen.get(s, 0)
    seen[s] = n + 1
    return f"{s}-{n}" if n else s


def _sections(name: str) -> list[tuple[str, str, list[str]]]:
    """docs/<name> as (heading, anchor, lines) per ## section, its text before the first as ("", "", lines).

    Each heading line in the lines carries its anchor as an explicit {#id}.
    """
    seen: dict[str, int] = {}
    sections: list[tuple[str, str, list[str]]] = [("", "", [])]
    fenced = False
    for line in (DOCS / name).read_text(encoding="utf-8").splitlines():
        if FENCE_RE.match(line):
            fenced = not fenced
        m = None if fenced else HEAD_RE.match(line)
        if not m:
            sections[-1][2].append(line)
            continue
        level, text = len(m.group(1)), m.group(2)
        if level == 1:
            continue
        anchor = _anchor(text, seen)
        if level == 2:
            sections.append((text, anchor, []))
        else:
            sections[-1][2].append(f"{m.group(1)} {text} {{#{anchor}}}")
    return sections


def _link_map() -> dict[tuple[str, str], tuple[str, str]]:
    """(file, anchor) to (slug, anchor) for every heading the md pages show; (file, "") to the file's first page."""
    links: dict[tuple[str, str], tuple[str, str]] = {}
    for slug, _title, _sec, _tab, _desc, name, heading in MD_PAGES:
        links.setdefault((name, ""), (slug, ""))
        for text, anchor, lines in _sections(name):
            if heading is not None and text != heading:
                continue
            if anchor:
                links[(name, anchor)] = (slug, "" if heading else anchor)
            for line in lines:
                m = re.search(r"\{#([^}]+)\}$", line)
                if m and not FENCE_RE.match(line):
                    links[(name, m.group(1))] = (slug, m.group(1))
    return links


def _href(href: str, name: str, slug: str, links: dict[tuple[str, str], tuple[str, str]]) -> str:
    """A link in docs/<name>, on the page slug, as a link of the site."""
    if re.match(r"[a-z]+:", href):
        return href
    path, _, frag = href.partition("#")
    target = posixpath.normpath(posixpath.join(posixpath.dirname(name), path)) if path else name
    if (target, frag) in links:
        to, anchor = links[(target, frag)]
        if to == slug and anchor:
            return f"#{anchor}"
        return f"{{ROOT}}{to}/" + (f"#{anchor}" if anchor else "")
    if not target.startswith("../") and (DOCS / target).is_file():
        return "{ROOT}" + target + (f"#{frag}" if frag else "")
    return f"{REPO}/blob/main/{posixpath.normpath(posixpath.join('docs', target))}" + (f"#{frag}" if frag else "")


def _md_body(slug: str, name: str, heading: str | None, links: dict[tuple[str, str], tuple[str, str]]) -> str:
    parts = []
    for text, anchor, lines in _sections(name):
        if heading is None:
            if anchor:
                parts.append(f"## {text} {{#{anchor}}}")
            parts.extend(lines)
        elif text == heading:
            # The section's heading is the page's title: its subheadings go up a level.
            parts.extend(line[1:] if line.startswith("###") and "{#" in line else line for line in lines)
    lines = "\n".join(parts).split("\n")
    tabs = examples(lines)
    for i in reversed(range(len(tabs))):
        lines[tabs[i].first : tabs[i].last + 1] = ["", f"EXAMPLE-{i}", ""]
    body = markdown.markdown("\n".join(lines), extensions=["tables", "fenced_code", "attr_list"])
    body = re.sub(r"<p>EXAMPLE-(\d+)</p>", lambda m: _tabs(tabs[int(m.group(1))]), body)

    def code(m: re.Match[str]) -> str:
        return f'<pre class="code-block" data-lang="{LANGS.get(m.group(1) or "", "text")}"><code>'

    body = re.sub(r'<pre><code(?: class="language-([\w+-]+)")?>', code, body)
    return re.sub(r'href="([^"]+)"', lambda m: f'href="{html.escape(_href(html.unescape(m.group(1)), name, slug, links))}"', body)


def _md_pages() -> dict[str, dict[str, object]]:
    links = _link_map()
    return {
        slug: {
            "section": section,
            "tab": tab,
            "slug": slug,
            "title": title,
            "description": desc,
            "keywords": f"{title} {name}",
            "body": _md_body(slug, name, heading, links),
        }
        for slug, title, section, tab, desc, name, heading in MD_PAGES
    }


# ---------------------------------------------------------------------------


def build_pages(version: str) -> list[dict[str, object]]:
    """Return all documentation pages grouped by section."""
    md = _md_pages()
    translation = _code(
        "tla",
        """A_increment ==
  /\\ (v_x < 5)
  /\\ LET r == Run_increment IN
     /\\ Assert(r.o # "assert", "tanny|assertion|increment|" \\o ToString(r.line))
     /\\ r.o # "raise"
     /\\ v_x' = r.s_x
     /\\ Assert((v_x' = (v_x + 1)), "tanny|conformance|increment|predicate")""",
        title="Main.tla (excerpt)",
    )
    return [
        # =====================================================================
        # SECTION 1: GET STARTED
        # =====================================================================
        {
            "section": "Get Started",
            "tab": "get-started",
            "slug": "",
            "title": "Tanny",
            "description": "A static model checker for Python and TypeScript specifications written with Temporal Typing: no code executed, no JVM, counterexamples in your language.",
            "keywords": "tanny model checker python typescript temporal typing tla+ manyan formal verification",
            "body": f"""
<p class="lead"><strong>A static model checker for Python and TypeScript specifications.</strong>
Tanny reads the <a href="{TT}/" target="_blank" rel="noopener">Temporal Typing</a> declarations on your Python or TypeScript classes,
translates each <code>Model</code> into TLA⁺ with the semantics of its language, and checks it in process with
<a href="https://manyan.julin.ai/" target="_blank" rel="noopener">Manyan</a>.</p>

<ul class="plain-points">
  <li><strong>Nothing executed.</strong> Tanny parses Python with Ruff's parser, and reads TypeScript through Temporal Typing's front-end, which type-checks it: your modules are never imported or run.</li>
  <li><strong>Counterexamples in your language.</strong> A failing trace names the Python or TypeScript actions, arguments and state variables.</li>
  <li><strong>No JVM.</strong> One Rust binary with Manyan linked in, on PyPI for Linux and macOS. TypeScript also needs Node.js 22 or later.</li>
</ul>

<p class="quick-links">
  <a href="{{ROOT}}get-started/quickstart/">Quick Start &rarr;</a> &middot;
  <a href="{TT}/tour/welcome/1.html">Interactive Tour (WASM) &nearr;</a> &middot;
  <a href="{{ROOT}}manual/commands/">Manual</a> &middot;
  <a href="{{ROOT}}internals/architecture/">Architecture</a>
</p>

<h2 id="install">Installation</h2>
{_code("bash", '''uv tool install tanny   # or: pip install tanny''')}

<h2 id="at-a-glance">At a Glance</h2>
<p>The hour clock of Lamport's <em>Specifying Systems</em>, written with Temporal Typing in Python:</p>
{
                _code(
                    "python",
                    '''from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Invariant, Model, State, prime, spec


@spec(
    init=Init(lambda s: s.hr in range(1, 13)),
    type_ok=Invariant(lambda s: s.hr in range(1, 13)),
)
@dataclass
class HourClock:
    hr: State[int]

    def tick(self) -> Annotated[None, Action(lambda s: prime(s.hr) == (s.hr + 1 if s.hr != 12 else 1))]:
        self.hr = self.hr + 1 if self.hr != 12 else 1


hour_clock_model = Model(HourClock)''',
                    title="hour_clock.py",
                )
            }
<p>And in TypeScript:</p>
{
                _code(
                    "typescript",
                    '''import { action, init, invariant, Model, prime, range, spec, type State } from "temporal-typing";

@spec({
  init: init((s: HourClock) => range(1, 13).includes(s.hr)),
  typeOk: invariant((s: HourClock) => 1 <= s.hr && s.hr <= 12),
})
export class HourClock {
  hr!: State<number>;

  @action((s: HourClock) => prime(s.hr) === (s.hr !== 12 ? s.hr + 1 : 1))
  tick(): void {
    this.hr = this.hr !== 12 ? this.hr + 1 : 1;
  }
}

export const hourClockModel = new Model(HourClock);''',
                    title="hour_clock.ts",
                )
            }
<p>Tanny gives each model one verdict. A <code>FAIL</code> comes with the shortest trace that breaks the specification, in the terms of the file's language:</p>
{
                _code(
                    "bash",
                    '''$ tanny check examples/
PASS examples/hour_clock.py::hour_clock_model  12 states
FAIL examples/die_hard.py::impl_model  invariant not_solved at examples/die_hard.py:55
    1. init: small=0, big=0
    2. fill_big() at examples/die_hard.py:65: small=0, big=5
    3. pour_big_to_small() at examples/die_hard.py:79: small=3, big=2
    4. empty_small() at examples/die_hard.py:68: small=0, big=2
    5. pour_big_to_small() at examples/die_hard.py:79: small=2, big=0
    6. fill_big() at examples/die_hard.py:65: small=2, big=5
    7. pour_big_to_small() at examples/die_hard.py:79: small=3, big=4''',
                )
            }
<p>The same check of a TypeScript file:</p>
{
                _code(
                    "bash",
                    '''$ tanny check die_hard.ts
FAIL die_hard.ts::implModel  invariant notSolved at die_hard.ts:52
    1. init: small=0, big=0
    2. fillBig() at die_hard.ts:64: small=0, big=5
    3. pourBigToSmall() at die_hard.ts:86: small=3, big=2
    4. emptySmall() at die_hard.ts:69: small=0, big=2
    5. pourBigToSmall() at die_hard.ts:86: small=2, big=0
    6. fillBig() at die_hard.ts:64: small=2, big=5
    7. pourBigToSmall() at die_hard.ts:86: small=3, big=4''',
                )
            }
<p>TypeScript needs Node.js 22 or later and <code>npm install temporal-typing</code>. <code>--inductive</code>, code with no Temporal Typing, <code>tanny lsp</code>, and <code>tanny mutate</code> of a directory or through MCP read Python only: see <a href="{{ROOT}}manual/commands/#python-and-typescript">Python and TypeScript</a>.</p>

<h2 id="what-it-checks">What Tanny Checks</h2>
<table>
  <thead><tr><th>Failure kind</th><th>What failed</th></tr></thead>
  <tbody>
    <tr><td><code>invariant</code>, <code>action-invariant</code></td><td>An <code>Invariant</code> or <code>ActionInvariant</code> in a reachable state or step</td></tr>
    <tr><td><code>property</code></td><td>A temporal <code>Property</code>, under weak and strong fairness</td></tr>
    <tr><td><code>assumption</code></td><td>An <code>Assume</code> clause on the constants</td></tr>
    <tr><td><code>conformance</code></td><td>A method body that does not do what its <code>Action</code>, <code>Ensures</code>, frame or return <code>Where</code> says</td></tr>
    <tr><td><code>contract</code></td><td>A function contract, for some argument in its domain</td></tr>
    <tr><td><code>refinement</code></td><td>A <code>Refines[A]</code> mapping that does not implement <code>A</code></td></tr>
    <tr><td><code>deadlock</code>, <code>assertion</code>, <code>runtime</code></td><td>A state with no action enabled, a failing <code>assert</code>, or a runtime error of the language</td></tr>
  </tbody>
</table>

<h2 id="next-steps">Where to Start</h2>
<ul>
  <li><strong>New to Temporal Typing?</strong> Take <a href="{TT}/tour/welcome/1.html">A Tour of Temporal Typing</a>: its lessons run Tanny in your browser.</li>
  <li><strong>Ready to install?</strong> Follow <a href="{{ROOT}}get-started/install/">Installation</a> and the <a href="{{ROOT}}get-started/quickstart/">Quick Start</a>.</li>
  <li><strong>Wiring it into CI?</strong> Read <a href="{{ROOT}}manual/exit-codes/">Exit Codes</a>, <a href="{{ROOT}}manual/json/">JSON Output</a> and <a href="{{ROOT}}manual/ci/">CI Integration</a>.</li>
</ul>
""",
        },
        {
            "section": "Get Started",
            "tab": "get-started",
            "slug": "get-started/why",
            "title": "Why Tanny?",
            "description": "Why a model checker for Python and TypeScript specifications, and the rules Tanny keeps so its verdicts can be trusted.",
            "keywords": "why motivation tlc tla+ mypy model checking python",
            "body": f"""
<p><code>typing</code> declares the values a program takes and <code>mypy</code> checks them. <a href="{TT}/" target="_blank" rel="noopener">Temporal Typing</a> declares how a program's state may change; Tanny checks it. It explores every reachable state of a <code>Model</code> and either proves each obligation within the model's bounds or gives the shortest trace that breaks one.</p>

<h2 id="specs-next-to-code">Specifications Next to the Code</h2>
<p>A TLA⁺ specification in its own file drifts from the code it describes. With Temporal Typing the specification is on the Python or TypeScript class, and Tanny checks the method bodies against it: when an action has both an <code>Action(...)</code> predicate and a body, a body that does something else is a <code>conformance</code> failure.</p>

<h2 id="comparison">How It Compares</h2>
<table>
  <thead><tr><th>Tool</th><th>Checks</th><th>Needs</th><th>Counterexamples</th></tr></thead>
  <tbody>
    <tr><td><code>python -m temporal_typing</code></td><td>Well-formedness: levels, bindings, domains</td><td>Python</td><td>None: diagnostics only</td></tr>
    <tr><td>TLA⁺ by hand + TLC</td><td>Every reachable state of a separate spec</td><td>A JVM</td><td>TLA⁺ traces</td></tr>
    <tr><td><strong>Tanny</strong></td><td>Every reachable state, liveness, contracts, refinement, and the code's conformance</td><td>Nothing: one binary (TypeScript also needs Node.js)</td><td>Python or TypeScript traces</td></tr>
  </tbody>
</table>

<h2 id="rules">The Rules It Keeps</h2>
{_admonition("important", "Never PASS for a check not made", f'<p>Tanny implements the <a href="{TT}/concepts/diagnostics/" target="_blank" rel="noopener">Temporal Typing checker specification</a>: a construct it cannot give its exact meaning in its language is an <code>ERROR</code>, never a silent <code>PASS</code>.</p>')}
<ul>
  <li><strong>The user's FAIL is the user's.</strong> A translation Manyan rejects is Tanny's bug: an <code>ERROR</code> of kind <code>internal</code>, never a <code>FAIL</code>.</li>
  <li><strong>Tested against an oracle.</strong> Every verdict Temporal Typing's conformance suite states must agree with Tanny's, and random specifications are checked against Python itself. See <a href="{{ROOT}}internals/testing/">Testing</a>.</li>
  <li><strong>Inspectable.</strong> <code>tanny translate</code> prints the TLA⁺ Manyan checks, so a verdict can be read down to the last step.</li>
</ul>
""",
        },
        md["get-started/install"],
        {
            "section": "Get Started",
            "tab": "get-started",
            "slug": "get-started/quickstart",
            "title": "Quick Start",
            "description": "Check your first Python or TypeScript specification with Tanny, break it, and read the counterexample.",
            "keywords": "quickstart tutorial counter tanny check translate json",
            "body": f"""
<p>This walkthrough checks a bounded counter, then breaks its code to see the counterexample Tanny gives. It is in Python; <a href="#typescript">step 6</a> does the same in TypeScript. The Python steps need Tanny and the <code>temporal-typing</code> package: <code>pip install tanny</code> installs both.</p>

<h2 id="write-a-spec">1. Write a Specification</h2>
<p>Save the following as <code>counter.py</code>:</p>
{
                _code(
                    "python",
                    '''from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, Requires, State, prime, spec


@spec(bounded=Invariant(lambda s: 0 <= s.x <= 5))
@dataclass
class Counter:
    x: State[int] = 0

    def increment(self) -> Annotated[
        None,
        Requires(lambda s: s.x < 5),
        Action(lambda s: prime(s.x) == s.x + 1),
    ]:
        self.x += 1

    def reset(self) -> Annotated[
        None,
        Action(lambda s: prime(s.x) == 0),
    ]:
        self.x = 0


counter_model = Model(Counter)''',
                    title="counter.py",
                )
            }

<h2 id="check">2. Check It</h2>
{
                _code(
                    "bash",
                    '''$ tanny check counter.py
PASS counter.py::counter_model  6 states''',
                )
            }
<p>Tanny explored all 6 reachable states: the invariant <code>bounded</code> holds in each, and each method body does what its <code>Action</code> says.</p>

<h2 id="break-it">3. Break It</h2>
<p>Change <code>self.x += 1</code> to <code>self.x += 2</code> and check again:</p>
{
                _code(
                    "bash",
                    '''$ tanny check counter.py
FAIL counter.py::counter_model  conformance increment at counter.py:15: predicate
    1. init: x=0''',
                )
            }
<p>From the initial state, <code>increment</code>'s body no longer satisfies its <code>Action</code> predicate. The exit code is <code>1</code>, so a CI step fails.</p>

<h2 id="translate">4. See the TLA⁺</h2>
{_code("bash", "$ tanny translate counter.py counter_model")}
<p><code>tanny translate</code> prints <code>Main.tla</code> and <code>Main.cfg</code>, the exact module and configuration Tanny gives Manyan. Each method body is a TLA⁺ operator, and each obligation a tagged <code>Assert</code>:</p>
{translation}

<h2 id="json">5. Machine-Readable Verdicts</h2>
{
                _code(
                    "bash",
                    '''$ tanny check --json counter.py''',
                )
            }
{
                _code(
                    "json",
                    '''{
  "diagnostics": [],
  "unread": [],
  "verdicts": [
    {
      "detail": "predicate",
      "file": "counter.py",
      "kind": "conformance",
      "model": "counter_model",
      "name": "increment",
      "trace": ["1. init: x=0"],
      "verdict": "FAIL",
      "warnings": []
    }
  ]
}''',
                )
            }
<h2 id="typescript">6. The Same in TypeScript</h2>
<p>Tanny reads a <code>.ts</code> file through Temporal Typing's TypeScript front-end, which needs Node.js 22 or later. In a project, run <code>npm install temporal-typing</code>, and save the following as <code>counter.ts</code>:</p>
{
                _code(
                    "typescript",
                    '''import { action, invariant, Model, prime, requires, spec, type State } from "temporal-typing";

@spec({ bounded: invariant((s: Counter) => 0 <= s.x && s.x <= 5) })
export class Counter {
  x: State<number> = 0;

  @requires((s: Counter) => s.x < 5)
  @action((s: Counter) => prime(s.x) === s.x + 1)
  increment(): void {
    this.x += 1;
  }

  @action((s: Counter) => prime(s.x) === 0)
  reset(): void {
    this.x = 0;
  }
}

export const counterModel = new Model(Counter);''',
                    title="counter.ts",
                )
            }
<p>Check it, change <code>this.x += 1</code> to <code>this.x += 2</code>, and check again. The commands and the verdicts are the same, and the trace is in TypeScript:</p>
{
                _code(
                    "bash",
                    '''$ tanny check counter.ts
PASS counter.ts::counterModel  6 states

$ tanny check counter.ts
FAIL counter.ts::counterModel  conformance increment at counter.ts:8: predicate
    1. init: x=0''',
                )
            }
<p><code>tanny translate counter.ts counterModel</code> and <code>tanny check --json counter.ts</code> work too. Only Python has <code>--inductive</code>, code with no Temporal Typing and <code>tanny lsp</code>: see <a href="{{ROOT}}manual/commands/#python-and-typescript">Python and TypeScript</a>.</p>

<p>Next: the <a href="{{ROOT}}manual/commands/">Commands</a> reference, or the <a href="{TT}/tour/welcome/1.html">Tour</a> to learn the specification language.</p>
""",
        },
        # =====================================================================
        # SECTION 2: MANUAL
        # =====================================================================
        md["manual/commands"],
        md["manual/discovery"],
        md["manual/verdicts"],
        md["manual/diagnostics"],
        md["manual/json"],
        md["manual/exit-codes"],
        md["manual/ci"],
        # =====================================================================
        # SECTION 3: INTERNALS
        # =====================================================================
        md["internals/architecture"],
        md["internals/testing"],
        md["internals/trust"],
        # =====================================================================
        # SECTION 4: REFERENCE
        # =====================================================================
        md["benchmarks"],
        md["roadmap"],
        md["changelog"],
    ]
