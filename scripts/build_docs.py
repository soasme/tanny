#!/usr/bin/env python3
"""Build the Tanny documentation site into .obj/site/.

The theme, layout and SEO are Temporal Typing's (scripts/build_docs.py there);
the pages are in _docs_content.py.
"""

from __future__ import annotations

import html
import json
import re
import shutil
import sys
from pathlib import Path

from _docs_content import build_pages

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_OUT = ROOT / ".obj" / "site"
NAME = "Tanny"
TAGLINE = "A static model checker for Python and TypeScript specifications written with Temporal Typing."
REPO = "https://github.com/soasme/tanny"
LANGUAGE = "Rust"
DOMAIN = "tanny.julin.ai"
SITE_URL = f"https://{DOMAIN}"
OG_IMAGE_URL = f"{SITE_URL}/assets/og.png"
TOUR_URL = "https://temporal-typing.julin.ai/tour/welcome/1.html"
ECOSYSTEM = [
    ("Temporal Typing", "https://temporal-typing.julin.ai/", False),
    ("Tanny", "https://tanny.julin.ai/", True),
    ("Manyan", "https://manyan.julin.ai/", False),
]
TABS = [
    ("get-started", "Get Started", "index.html"),
    ("manual", "Manual", "manual/commands/index.html"),
    ("internals", "Internals", "internals/architecture/index.html"),
]

# ⊨, "satisfies": the verdict a model checker gives
LOGO_SVG = """<svg class="brand-mark" viewBox="0 0 24 24" width="18" height="18" fill="none" aria-hidden="true">
  <rect x="3" y="3" width="18" height="18" rx="2" stroke="currentColor" stroke-width="2"/>
  <path d="M8.5 6.5v11M8.5 10h7M8.5 14h7" stroke="var(--accent)" stroke-width="1.9"/>
</svg>"""

GITHUB_SVG = """<svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
  <path d="M12 .5C5.65.5.5 5.65.5 12c0 5.08 3.29 9.39 7.86 10.91.57.1.78-.25.78-.55v-1.94c-3.2.7-3.87-1.54-3.87-1.54-.52-1.33-1.28-1.68-1.28-1.68-1.05-.72.08-.7.08-.7 1.16.08 1.77 1.19 1.77 1.19 1.03 1.76 2.7 1.25 3.36.96.1-.75.4-1.25.73-1.54-2.55-.29-5.23-1.28-5.23-5.68 0-1.25.45-2.28 1.18-3.08-.12-.29-.51-1.46.11-3.04 0 0 .97-.31 3.17 1.18a11 11 0 0 1 5.78 0c2.2-1.49 3.17-1.18 3.17-1.18.62 1.58.23 2.75.11 3.04.74.8 1.18 1.83 1.18 3.08 0 4.41-2.69 5.38-5.25 5.67.41.36.78 1.06.78 2.14v3.17c0 .31.21.66.79.55A11.51 11.51 0 0 0 23.5 12C23.5 5.65 18.35.5 12 .5Z"/>
</svg>"""

PY_KW = {
    "from",
    "import",
    "as",
    "class",
    "def",
    "return",
    "if",
    "elif",
    "else",
    "for",
    "while",
    "in",
    "not",
    "and",
    "or",
    "is",
    "pass",
    "assert",
    "raise",
    "lambda",
    "True",
    "False",
    "None",
    "with",
    "try",
    "except",
}
TT_KW = {
    "Action",
    "ActionInvariant",
    "Assume",
    "Constant",
    "Ensures",
    "Fairness",
    "Ghost",
    "Init",
    "Invariant",
    "Model",
    "ModelValue",
    "Modifies",
    "Property",
    "Pure",
    "Refines",
    "Requires",
    "Role",
    "State",
    "Symmetry",
    "Where",
    "spec",
    "clauses_of",
    "prime",
    "unchanged",
    "enabled",
    "implies",
    "choose",
    "always",
    "eventually",
    "leads_to",
    "weak_fairness",
    "strong_fairness",
}
# the names temporal-typing exports to TypeScript that Python spells differently
TS_TT_KW = {"action", "init", "invariant", "requires", "ensures", "modifies", "range", "equal", "actionInvariant", "assume"}
PY_BI = {
    "int",
    "bool",
    "str",
    "tuple",
    "list",
    "set",
    "frozenset",
    "dict",
    "range",
    "len",
    "min",
    "max",
    "sum",
    "abs",
    "all",
    "any",
    "Annotated",
    "Protocol",
    "Generic",
    "TypeVar",
    "Literal",
    "Enum",
    "dataclass",
}
TS_KW = {
    "import",
    "export",
    "from",
    "class",
    "return",
    "if",
    "else",
    "for",
    "while",
    "const",
    "let",
    "new",
    "this",
    "true",
    "false",
    "null",
    "undefined",
    "type",
    "void",
    "readonly",
}
TLA_KW = {
    "MODULE",
    "EXTENDS",
    "VARIABLE",
    "VARIABLES",
    "CONSTANT",
    "CONSTANTS",
    "ASSUME",
    "IF",
    "THEN",
    "ELSE",
    "LET",
    "IN",
    "UNCHANGED",
    "ENABLED",
    "CHOOSE",
    "INSTANCE",
    "WITH",
    "THEOREM",
    "TRUE",
    "FALSE",
}

PY_TOK = re.compile(
    r'(#[^\n]*)|("""[\s\S]*?"""|\'\'\'[\s\S]*?\'\'\'|"(?:\\.|[^"\\\n])*"|\'(?:\\.|[^\'\\\n])*\')|(@[A-Za-z_]\w*)|(\b\d+\b)|(\b[A-Za-z_]\w*\b)'
)
TS_TOK = re.compile(
    r'(//[^\n]*|/\*[\s\S]*?\*/)|("(?:\\.|[^"\\\n])*"|\'(?:\\.|[^\'\\\n])*\'|`[^`]*`)|(@[A-Za-z_]\w*)|(\b\d+n?\b)|(\b[A-Za-z_]\w*\b)'
)
TLA_TOK = re.compile(r'(\\\*[^\n]*)|("(?:\\.|[^"\\\n])*")|(\b\d+\b)|(\b[A-Za-z_]\w*\b)')
BASH_TOK = re.compile(r'(#[^\n]*)|("(?:\\.|[^"\\\n])*"|\'(?:\\.|[^\'\\\n])*\')|(^\$\s)', re.MULTILINE)


def highlight_code(raw: str, lang: str) -> str:
    if lang in ("python", "typescript"):
        ts = lang == "typescript"
        token = TS_TOK if ts else PY_TOK
        keywords = TS_KW if ts else PY_KW
        builtins = {"number", "string", "boolean", "bigint"} if ts else PY_BI

        def repl(m: re.Match[str]) -> str:
            cmt, s, dec, num, ident = m.groups()
            if cmt:
                return f'<span class="tok-cmt">{html.escape(cmt)}</span>'
            if s:
                return f'<span class="tok-str">{html.escape(s)}</span>'
            if dec:
                return f'<span class="tok-dec">{html.escape(dec)}</span>'
            if num:
                return f'<span class="tok-num">{html.escape(num)}</span>'
            if ident in keywords:
                return f'<span class="tok-kw">{html.escape(ident)}</span>'
            if ident in TT_KW or (ts and ident in TS_TT_KW):
                return f'<span class="tok-tt">{html.escape(ident)}</span>'
            if ident in builtins:
                return f'<span class="tok-bi">{html.escape(ident)}</span>'
            return html.escape(ident)

        out = []
        last = 0
        for m in token.finditer(raw):
            if m.start() > last:
                out.append(html.escape(raw[last : m.start()]))
            out.append(repl(m))
            last = m.end()
        if last < len(raw):
            out.append(html.escape(raw[last:]))
        return "".join(out)

    if lang == "tla":
        out = []
        last = 0
        for m in TLA_TOK.finditer(raw):
            if m.start() > last:
                out.append(html.escape(raw[last : m.start()]))
            cmt, s, num, ident = m.groups()
            if cmt:
                out.append(f'<span class="tok-cmt">{html.escape(cmt)}</span>')
            elif s:
                out.append(f'<span class="tok-str">{html.escape(s)}</span>')
            elif num:
                out.append(f'<span class="tok-num">{html.escape(num)}</span>')
            elif ident in TLA_KW:
                out.append(f'<span class="tok-kw">{html.escape(ident)}</span>')
            else:
                out.append(html.escape(ident))
            last = m.end()
        if last < len(raw):
            out.append(html.escape(raw[last:]))
        return "".join(out)

    if lang == "bash":
        out = []
        last = 0
        for m in BASH_TOK.finditer(raw):
            if m.start() > last:
                out.append(html.escape(raw[last : m.start()]))
            cmt, s, prompt = m.groups()
            if cmt:
                out.append(f'<span class="tok-cmt">{html.escape(cmt)}</span>')
            elif s:
                out.append(f'<span class="tok-str">{html.escape(s)}</span>')
            elif prompt:
                out.append(f'<span class="tok-prompt">{html.escape(prompt)}</span>')
            last = m.end()
        if last < len(raw):
            out.append(html.escape(raw[last:]))
        return "".join(out)

    return html.escape(raw)


CODE_BLOCK_RE = re.compile(r'<pre class="code-block"([^>]*)><code>([\s\S]*?)</code></pre>')
HEADING_RE = re.compile(r"<(h[23])\s+([^>]*?)>([\s\S]*?)</\1>")


def render_run(run: str) -> str:
    """What an example's commands printed: each command after a `$ `, its output under it."""
    lines = [f'<span class="code-cmd">{html.escape(x)}</span>' if x.startswith("$ ") else html.escape(x) for x in run.split("\n")]
    return f'<pre class="code-pre code-run"><code>{chr(10).join(lines)}</code></pre>'


def enhance_body(body_html: str, rel_root: str) -> tuple[str, list[tuple[str, str, str]]]:
    """Highlight code blocks, add anchor links, extract right-hand TOC entries."""
    body_html = body_html.replace("{ROOT}", rel_root)

    def render_code(m: re.Match[str]) -> str:
        attrs = m.group(1)
        code_raw = html.unescape(m.group(2))
        lang_m = re.search(r'data-lang="([^"]+)"', attrs)
        title_m = re.search(r'data-title="([^"]+)"', attrs)
        tour_m = re.search(r'data-tour="([^"]+)"', attrs)
        run_m = re.search(r'data-run="([^"]*)"', attrs)
        lang = lang_m.group(1) if lang_m else "text"
        label = title_m.group(1) if title_m else lang
        tour_btn = f'<a class="code-tour-btn" href="{rel_root}{tour_m.group(1)}">Try in Tour &nearr;</a>' if tour_m else ""
        highlighted = highlight_code(code_raw, {"ts": "typescript"}.get(lang, lang))
        return (
            f'<div class="code-wrap" data-lang="{html.escape(lang)}">'
            '<div class="code-head">'
            f'<span class="code-label"{"" if title_m else " data-plain"}>{html.escape(label)}</span>'
            '<div class="code-actions">'
            f"{tour_btn}"
            '<button type="button" class="code-copy" aria-label="Copy code">Copy</button>'
            "</div></div>"
            f'<pre class="code-pre"><code>{highlighted}</code></pre>'
            f"{render_run(html.unescape(run_m.group(1))) if run_m else ''}"
            "</div>"
        )

    body_html = CODE_BLOCK_RE.sub(render_code, body_html)

    toc: list[tuple[str, str, str]] = []

    def handle_heading(m: re.Match[str]) -> str:
        tag, attrs, inner = m.group(1), m.group(2), m.group(3)
        id_m = re.search(r'data-toc-id="([^"]+)"', attrs) or re.search(r'id="([^"]+)"', attrs)
        if not id_m:
            return m.group(0)
        hid = id_m.group(1)
        label_m = re.search(r'data-toc-label="([^"]+)"', attrs)
        label = label_m.group(1) if label_m else re.sub(r"<[^>]+>", "", inner).replace("#", "").strip()
        toc.append((tag, hid, label))
        if 'class="anchor"' in inner:
            return m.group(0)
        return f'<{tag} {attrs}>{inner}<a class="anchor" href="#{hid}" aria-label="Link to {html.escape(label)}">#</a></{tag}>'

    body_html = HEADING_RE.sub(handle_heading, body_html)
    return body_html, toc


DOCS_CSS = r"""
:root {
  --bg: #ffffff;
  --surface: #f5f5f4;
  --fg: #1c1917;
  --text: #292524;
  --muted: #57534e;
  --line: #d6d3d1;
  --line-soft: #e7e5e4;
  --accent: #0e7490;
  --accent-hover: #155e75;
  --tok-kw: #7e22ce;
  --tok-tt: #0e7490;
  --tok-bi: #1d4ed8;
  --tok-str: #166534;
  --tok-num: #9a3412;
  --tok-cmt: #78716c;
  --tok-dec: #9a3412;
  --tok-prompt: #78716c;
  --font-sans: -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif;
  --font-mono: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
}

[data-theme="dark"] {
  --bg: #141413;
  --surface: #1c1b1a;
  --fg: #f5f5f4;
  --text: #d6d3d1;
  --muted: #a8a29e;
  --line: #2e2c2a;
  --line-soft: #242321;
  --accent: #38b2c4;
  --accent-hover: #67d3e3;
  --tok-kw: #c084fc;
  --tok-tt: #38b2c4;
  --tok-bi: #60a5fa;
  --tok-str: #4ade80;
  --tok-num: #fbbf24;
  --tok-cmt: #78716c;
  --tok-dec: #fb923c;
  --tok-prompt: #78716c;
}

* { box-sizing: border-box; }
html { scroll-padding-top: 68px; }
body {
  margin: 0;
  background: var(--bg);
  color: var(--text);
  font-family: var(--font-sans);
  font-size: 15px;
  line-height: 1.65;
}
a { color: var(--accent); text-decoration: none; }
a:hover { color: var(--accent-hover); text-decoration: underline; }

/* Header */
.site-header {
  position: sticky;
  top: 0;
  z-index: 40;
  height: 52px;
  background: var(--bg);
  border-bottom: 1px solid var(--line);
}
.header-inner {
  max-width: 1360px;
  height: 100%;
  margin: 0 auto;
  padding: 0 20px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
}
.header-left { display: flex; align-items: center; gap: 22px; min-width: 0; }
.menu-toggle {
  display: none;
  background: none;
  border: 1px solid var(--line);
  border-radius: 3px;
  color: var(--fg);
  padding: 4px 8px;
  cursor: pointer;
  font-size: 15px;
  line-height: 1;
}
.brand {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  color: var(--fg);
  font-weight: 700;
  font-size: 15px;
  letter-spacing: -0.01em;
  white-space: nowrap;
}
.brand > span { overflow: hidden; text-overflow: ellipsis; }
.brand-mark { flex-shrink: 0; }
.brand:hover { color: var(--fg); text-decoration: none; }
.version-tag {
  font-family: var(--font-mono);
  font-size: 12px;
  font-weight: 400;
  color: var(--muted);
}
.top-nav { display: flex; align-items: center; gap: 16px; }
.top-nav a { font-size: 14px; color: var(--muted); white-space: nowrap; }
.top-nav a:hover { color: var(--fg); text-decoration: none; }
.top-nav a.active { color: var(--fg); font-weight: 600; }
.top-nav .nav-sep { width: 1px; height: 14px; background: var(--line); }
.top-nav a.eco-link { font-size: 13px; color: var(--muted); }
.header-right { display: flex; align-items: center; gap: 8px; flex-shrink: 0; }
.search-trigger {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  padding: 4px 10px;
  border-radius: 3px;
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--muted);
  font-family: var(--font-sans);
  font-size: 13px;
  cursor: pointer;
}
.search-trigger:hover { border-color: var(--muted); color: var(--fg); }
.search-trigger kbd {
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--muted);
}
.icon-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 30px;
  height: 30px;
  border-radius: 3px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--muted);
  cursor: pointer;
}
.icon-btn:hover { color: var(--fg); border-color: var(--line); text-decoration: none; }

/* 3-Column Manual Layout */
.layout {
  max-width: 1360px;
  margin: 0 auto;
  display: grid;
  grid-template-columns: 236px minmax(0, 1fr) 210px;
  min-height: calc(100vh - 52px);
}

/* Left Sidebar */
.sidebar {
  position: sticky;
  top: 52px;
  height: calc(100vh - 52px);
  overflow-y: auto;
  padding: 20px 14px 40px 20px;
  border-right: 1px solid var(--line-soft);
}
.nav-group { margin-bottom: 18px; }
.nav-group-title {
  font-size: 12px;
  font-weight: 700;
  color: var(--fg);
  margin: 0 0 6px;
}
.nav-list { list-style: none; margin: 0; padding: 0; }
.nav-list a {
  display: block;
  padding: 3px 0 3px 10px;
  font-size: 13.5px;
  color: var(--muted);
  border-left: 2px solid transparent;
}
.nav-list a:hover { color: var(--fg); text-decoration: none; }
.nav-list a.active { color: var(--fg); border-left-color: var(--accent); font-weight: 600; }

/* Main Content */
.content-col { min-width: 0; padding: 28px 40px 64px; }
.content-inner { max-width: 760px; margin: 0 auto; }
.breadcrumbs { font-size: 12.5px; color: var(--muted); margin-bottom: 4px; }
.content-inner h1 {
  margin: 0 0 16px;
  font-size: 28px;
  line-height: 1.22;
  letter-spacing: -0.02em;
  color: var(--fg);
}
.content-inner h2 {
  margin: 34px 0 10px;
  padding-bottom: 5px;
  border-bottom: 1px solid var(--line-soft);
  font-size: 20px;
  line-height: 1.3;
  color: var(--fg);
}
.content-inner h3 { margin: 22px 0 8px; font-size: 16px; color: var(--fg); }
.anchor {
  margin-left: 6px;
  color: var(--muted);
  opacity: 0;
  font-weight: 400;
}
h2:hover .anchor, h3:hover .anchor, .anchor:focus { opacity: 1; text-decoration: none; color: var(--accent); }
.content-inner p { margin: 0 0 14px; }
.content-inner p.lead { font-size: 16px; color: var(--fg); }
.content-inner p.quick-links { font-size: 14.5px; margin: 16px 0 24px; }
.content-inner ul, .content-inner ol { margin: 0 0 14px; padding-left: 22px; }
.content-inner li { margin-bottom: 5px; }
.content-inner code {
  font-family: var(--font-mono);
  font-size: 0.87em;
  background: var(--surface);
  color: var(--fg);
  padding: 1px 4px;
  border-radius: 3px;
}
.content-inner table {
  width: 100%;
  border-collapse: collapse;
  margin: 12px 0 18px;
  font-size: 13.8px;
}
.content-inner th, .content-inner td {
  text-align: left;
  padding: 7px 10px;
  border-bottom: 1px solid var(--line-soft);
  vertical-align: top;
}
.content-inner th {
  font-weight: 600;
  color: var(--fg);
  border-bottom: 1px solid var(--line);
  background: var(--surface);
}
.two-col { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 14px; margin-bottom: 14px; }
.formula-box {
  padding: 10px 14px;
  margin: 14px 0;
  background: var(--surface);
  border-left: 2px solid var(--line);
}
.formula-box code { background: transparent; font-size: 14.5px; }

/* An example in several languages: a tab for each, each with its code and what it prints */
.code-tabs { margin: 12px 0 16px; }
.code-tabs > .code-wrap { margin: 0 0 8px; }
.code-tabs.tabbed > .code-wrap { margin: 0; border-top-left-radius: 0; }
.code-tabs > .code-wrap[hidden] { display: none; }
.code-tabs.tabbed .code-label[data-plain] { visibility: hidden; }
.tab-bar { display: flex; gap: 2px; }
.tab-bar button {
  font-family: var(--font-sans);
  font-size: 12.5px;
  padding: 4px 12px;
  border: 1px solid var(--line-soft);
  border-bottom: 0;
  border-radius: 3px 3px 0 0;
  background: var(--bg);
  color: var(--muted);
  cursor: pointer;
}
.tab-bar button[aria-selected="true"] { background: var(--surface); color: var(--fg); font-weight: 600; }

/* Code Blocks */
.code-wrap {
  margin: 12px 0 16px;
  border: 1px solid var(--line-soft);
  border-radius: 3px;
  background: var(--surface);
}
.code-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 4px 10px;
  border-bottom: 1px solid var(--line-soft);
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--muted);
}
.code-actions { display: flex; align-items: center; gap: 10px; }
.code-copy, .code-tour-btn {
  font-family: var(--font-sans);
  font-size: 12px;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--muted);
  cursor: pointer;
}
.code-copy:hover, .code-tour-btn:hover { color: var(--accent); text-decoration: underline; }
.code-pre {
  margin: 0;
  padding: 12px 14px;
  overflow-x: auto;
  font-family: var(--font-mono);
  font-size: 13px;
  line-height: 1.52;
}
.code-pre code { background: transparent; padding: 0; font-size: inherit; color: var(--fg); }
.code-run { border-top: 1px solid var(--line-soft); color: var(--muted); }
.code-cmd { color: var(--fg); font-weight: 600; }
.tok-kw { color: var(--tok-kw); font-weight: 600; }
.tok-tt { color: var(--tok-tt); font-weight: 600; }
.tok-bi { color: var(--tok-bi); }
.tok-str { color: var(--tok-str); }
.tok-num { color: var(--tok-num); }
.tok-cmt { color: var(--tok-cmt); font-style: italic; }
.tok-dec { color: var(--tok-dec); }
.tok-prompt { color: var(--tok-prompt); user-select: none; }

/* Notes / Warnings */
.admonition {
  margin: 16px 0;
  padding: 10px 14px;
  background: var(--surface);
  border-left: 3px solid var(--accent);
  font-size: 14px;
}
.admonition.warning { border-left-color: #b45309; }
.admonition.important { border-left-color: var(--fg); }
.admonition-title { font-weight: 600; color: var(--fg); margin-bottom: 4px; }
.admonition-body p:last-child { margin-bottom: 0; }

/* API Reference Entries (pkg.go.dev style) */
.api-card {
  margin: 24px 0;
  padding-top: 16px;
  border-top: 1px solid var(--line-soft);
}
.api-card > h3 {
  margin: 0 0 6px !important;
  font-size: 14px !important;
  line-height: 1.5;
  overflow-x: auto;
}
.api-card > h3 code {
  background: var(--surface);
  padding: 3px 7px;
  font-size: 13.5px;
  color: var(--fg);
}
.api-meta {
  display: flex;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;
  margin-bottom: 8px;
  font-size: 12.5px;
  color: var(--muted);
}
.api-badge { font-family: var(--font-mono); color: var(--muted); }
.api-tla { color: var(--muted); }
.api-body p:last-child { margin-bottom: 0; }
.example-meta { font-size: 13.5px; color: var(--muted); margin-top: -6px !important; }

/* Prev / Next */
.page-pager {
  margin-top: 40px;
  padding-top: 16px;
  border-top: 1px solid var(--line-soft);
  display: flex;
  justify-content: space-between;
  gap: 16px;
  font-size: 14px;
}
.pager-link { display: inline-flex; align-items: baseline; gap: 6px; }

/* Right TOC */
.toc-col {
  position: sticky;
  top: 52px;
  height: calc(100vh - 52px);
  overflow-y: auto;
  padding: 24px 16px 40px 10px;
}
.toc-title { font-size: 12px; font-weight: 700; color: var(--fg); margin: 0 0 8px; }
.toc-list {
  list-style: none;
  margin: 0;
  padding: 0;
  border-left: 1px solid var(--line-soft);
}
.toc-list a {
  display: block;
  padding: 3px 0 3px 10px;
  font-size: 12.5px;
  line-height: 1.45;
  color: var(--muted);
  border-left: 2px solid transparent;
  margin-left: -1px;
}
.toc-list a:hover { color: var(--fg); text-decoration: none; }
.toc-list a.active { color: var(--fg); border-left-color: var(--accent); font-weight: 600; }
.toc-list li.toc-h3 a { padding-left: 18px; font-size: 12px; }

/* Search Modal */
.search-backdrop {
  position: fixed;
  inset: 0;
  background: rgba(20, 20, 19, 0.45);
  display: none;
  align-items: flex-start;
  justify-content: center;
  padding-top: 10vh;
  z-index: 100;
}
.search-backdrop.open { display: flex; }
.search-modal {
  width: 540px;
  max-width: 92vw;
  background: var(--bg);
  border: 1px solid var(--line);
  border-radius: 4px;
  overflow: hidden;
}
.search-input-wrap { padding: 10px 14px; border-bottom: 1px solid var(--line); }
.search-input {
  width: 100%;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--fg);
  font-size: 14.5px;
  font-family: var(--font-sans);
}
.search-results { max-height: 55vh; overflow-y: auto; padding: 6px; }
.search-item { display: block; padding: 7px 10px; border-radius: 3px; color: var(--text); }
.search-item:hover, .search-item.selected { background: var(--surface); text-decoration: none; }
.search-item-title { font-size: 13.8px; font-weight: 600; color: var(--fg); }
.search-item-meta { font-size: 12px; color: var(--muted); }
.search-empty { padding: 18px; text-align: center; font-size: 13.5px; color: var(--muted); }

.sidebar-backdrop { display: none; }

@media (max-width: 1120px) {
  .layout { grid-template-columns: 224px minmax(0, 1fr); }
  .toc-col { display: none; }
}
@media (max-width: 820px) {
  .layout { grid-template-columns: minmax(0, 1fr); }
  .header-inner { padding: 0 12px; gap: 8px; }
  .header-left { gap: 10px; }
  .header-right { gap: 2px; }
  .menu-toggle { display: inline-flex; }
  .top-nav, .version-tag, .search-trigger kbd { display: none; }
  .sidebar {
    position: fixed;
    top: 52px;
    left: 0;
    bottom: 0;
    width: 260px;
    z-index: 60;
    background: var(--bg);
    transform: translateX(-100%);
    transition: transform 0.14s ease-out;
  }
  .sidebar.open { transform: translateX(0); }
  .sidebar-backdrop.open {
    display: block;
    position: fixed;
    inset: 52px 0 0 0;
    background: rgba(20, 20, 19, 0.35);
    z-index: 50;
  }
  .content-col { padding: 20px 16px 48px; }
  .content-inner table { display: block; overflow-x: auto; }
  .two-col { grid-template-columns: minmax(0, 1fr); }
}
"""
DOCS_JS = r"""
(function() {
  const root = document.documentElement;
  const relRoot = document.body.getAttribute("data-root") || "";

  // Theme toggle
  const themeBtn = document.getElementById("theme-toggle");
  function setTheme(t) {
    root.setAttribute("data-theme", t);
    try { localStorage.setItem("docs-theme", t); } catch (_) {}
    if (themeBtn) themeBtn.textContent = t === "dark" ? "☀" : "☾";
  }
  const saved = (() => { try { return localStorage.getItem("docs-theme"); } catch (_) { return null; } })();
  const initial = saved || (window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light");
  setTheme(initial);
  if (themeBtn) {
    themeBtn.addEventListener("click", () => setTheme(root.getAttribute("data-theme") === "dark" ? "light" : "dark"));
  }

  // Mobile sidebar
  const menuBtn = document.getElementById("menu-toggle");
  const sidebar = document.getElementById("sidebar");
  const sbBack = document.getElementById("sidebar-backdrop");
  function toggleSidebar(open) {
    sidebar.classList.toggle("open", open);
    sbBack.classList.toggle("open", open);
  }
  if (menuBtn) menuBtn.addEventListener("click", () => toggleSidebar(!sidebar.classList.contains("open")));
  if (sbBack) sbBack.addEventListener("click", () => toggleSidebar(false));

  // An example in several languages: one tab shown, the language chosen kept across pages
  const LANG_NAMES = { python: "Python", ts: "TypeScript" };
  const groups = [...document.querySelectorAll(".code-tabs")];
  function showLang(lang, fallback) {
    groups.forEach((g) => {
      const wraps = [...g.children].filter((c) => c.classList.contains("code-wrap"));
      const pick = wraps.some((w) => w.dataset.lang === lang) ? lang : fallback ? wraps[0].dataset.lang : null;
      if (!pick) return;
      wraps.forEach((w) => { w.hidden = w.dataset.lang !== pick; });
      g.querySelectorAll(".tab-bar button").forEach((b) => b.setAttribute("aria-selected", String(b.dataset.lang === pick)));
    });
  }
  groups.forEach((g) => {
    const bar = document.createElement("div");
    bar.className = "tab-bar";
    bar.setAttribute("role", "tablist");
    [...g.children].filter((c) => c.classList.contains("code-wrap")).forEach((w) => {
      const b = document.createElement("button");
      b.type = "button";
      b.setAttribute("role", "tab");
      b.dataset.lang = w.dataset.lang;
      b.textContent = LANG_NAMES[w.dataset.lang] || w.dataset.lang;
      b.addEventListener("click", () => {
        try { localStorage.setItem("docs-lang", b.dataset.lang); } catch (_) {}
        showLang(b.dataset.lang, false);
      });
      bar.appendChild(b);
    });
    g.insertBefore(bar, g.firstChild);
    g.classList.add("tabbed");
  });
  const savedLang = (() => { try { return localStorage.getItem("docs-lang"); } catch (_) { return null; } })();
  showLang(savedLang || "python", true);

  // Copy code buttons
  document.querySelectorAll(".code-copy").forEach((btn) => {
    btn.addEventListener("click", () => {
      const code = btn.closest(".code-wrap").querySelector("pre code").textContent;
      if (navigator.clipboard) {
        navigator.clipboard.writeText(code).then(() => {
          btn.textContent = "Copied!";
          setTimeout(() => { btn.textContent = "Copy"; }, 1200);
        });
      }
    });
  });

  // Scroll-spy for right-hand TOC
  const tocLinks = [...document.querySelectorAll(".toc-list a")];
  if (tocLinks.length && "IntersectionObserver" in window) {
    const map = new Map();
    tocLinks.forEach((a) => {
      const id = a.getAttribute("href").slice(1);
      const el = document.getElementById(id);
      if (el) map.set(el, a);
    });
    const obs = new IntersectionObserver((entries) => {
      for (const e of entries) {
        if (e.isIntersecting) {
          tocLinks.forEach((a) => a.classList.remove("active"));
          const link = map.get(e.target);
          if (link) link.classList.add("active");
        }
      }
    }, { rootMargin: "-72px 0px -72% 0px", threshold: 0 });
    map.forEach((_, el) => obs.observe(el));
  }

  // Search Modal (Cmd+K / Ctrl+K / '/')
  const backdrop = document.getElementById("search-backdrop");
  const input = document.getElementById("search-input");
  const resultsEl = document.getElementById("search-results");
  const trigger = document.getElementById("search-trigger");
  let indexData = null;
  let selIdx = 0;

  async function ensureIndex() {
    if (indexData) return indexData;
    try {
      const r = await fetch(relRoot + "assets/search-index.json");
      indexData = await r.json();
    } catch (_) {
      indexData = [];
    }
    return indexData;
  }

  function esc(s) { return String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;"); }

  function renderResults(q) {
    const query = q.trim().toLowerCase();
    const items = (indexData || []).filter((it) => {
      if (!query) return it.kind === "page";
      return (it.title + " " + it.section + " " + it.text).toLowerCase().includes(query);
    }).slice(0, 14);
    selIdx = 0;
    if (!items.length) {
      resultsEl.innerHTML = '<div class="search-empty">No matching documentation found.</div>';
      return;
    }
    resultsEl.innerHTML = items.map((it, i) =>
      '<a class="search-item' + (i === 0 ? " selected" : "") + '" href="' + relRoot + it.url + '">' +
      '<div class="search-item-title">' + esc(it.title) + '</div>' +
      '<div class="search-item-meta">' + esc(it.section) + (it.desc ? " · " + esc(it.desc) : "") + '</div></a>'
    ).join("");
  }

  async function openSearch() {
    backdrop.classList.add("open");
    await ensureIndex();
    input.value = "";
    renderResults("");
    input.focus();
  }
  function closeSearch() { backdrop.classList.remove("open"); }

  if (trigger) trigger.addEventListener("click", openSearch);
  backdrop.addEventListener("click", (e) => { if (e.target === backdrop) closeSearch(); });
  input.addEventListener("input", () => renderResults(input.value));
  input.addEventListener("keydown", (e) => {
    const items = [...resultsEl.querySelectorAll(".search-item")];
    if (e.key === "Escape") { closeSearch(); return; }
    if (!items.length) return;
    if (e.key === "ArrowDown") { e.preventDefault(); selIdx = (selIdx + 1) % items.length; }
    else if (e.key === "ArrowUp") { e.preventDefault(); selIdx = (selIdx - 1 + items.length) % items.length; }
    else if (e.key === "Enter") { e.preventDefault(); items[selIdx].click(); return; }
    items.forEach((el, i) => el.classList.toggle("selected", i === selIdx));
  });

  document.addEventListener("keydown", (e) => {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      backdrop.classList.contains("open") ? closeSearch() : openSearch();
    } else if (e.key === "/" && !backdrop.classList.contains("open") && document.activeElement.tagName !== "INPUT" && document.activeElement.tagName !== "TEXTAREA") {
      e.preventDefault();
      openSearch();
    } else if (e.key === "Escape" && backdrop.classList.contains("open")) {
      closeSearch();
    }
  });
})();
"""


def read_version() -> str:
    txt = (ROOT / "pyproject.toml").read_text(encoding="utf-8")
    m = re.search(r'^version\s*=\s*"([^"]+)"', txt, re.MULTILINE)
    assert m, "pyproject.toml has no version"
    return m.group(1)


def page_href(slug: str) -> str:
    return "index.html" if not slug else f"{slug}/index.html"


def rel_root_for(slug: str) -> str:
    if not slug:
        return ""
    depth = len(slug.split("/"))
    return "../" * depth


def build_sidebar(pages: list[dict[str, object]], cur_slug: str, rel_root: str) -> str:
    sections: list[tuple[str, list[dict[str, object]]]] = []
    for p in pages:
        sec = str(p["section"])
        if not sections or sections[-1][0] != sec:
            sections.append((sec, []))
        sections[-1][1].append(p)

    parts = []
    for sec, sec_pages in sections:
        links = []
        for p in sec_pages:
            slug = str(p["slug"])
            href = rel_root + page_href(slug)
            cls = ' class="active"' if slug == cur_slug else ""
            links.append(f'<li><a href="{href}"{cls}>{html.escape(str(p["title"]))}</a></li>')
        parts.append(
            f'<div class="nav-group"><div class="nav-group-title">{html.escape(sec)}</div>'
            f'<ul class="nav-list">{"".join(links)}</ul></div>'
        )
    parts.append(
        '<div class="nav-group"><div class="nav-group-title">Interactive</div>'
        f'<ul class="nav-list"><li><a href="{TOUR_URL}">A Tour of Temporal Typing &nearr;</a></li></ul></div>'
    )
    eco_links = []
    for ename, eurl, is_current in ECOSYSTEM:
        if is_current:
            eco_links.append(f'<li><a href="{rel_root}index.html" class="active">{html.escape(ename)}</a></li>')
        else:
            eco_links.append(f'<li><a href="{eurl}">{html.escape(ename)} &nearr;</a></li>')
    parts.append(
        '<div class="nav-group"><div class="nav-group-title">Ecosystem</div>'
        f'<ul class="nav-list">{"".join(eco_links)}</ul></div>'
    )
    return "\n".join(parts)


def render_page(
    pages: list[dict[str, object]],
    idx: int,
    version: str,
) -> tuple[str, list[dict[str, str]]]:
    p = pages[idx]
    slug = str(p["slug"])
    title = str(p["title"])
    section = str(p["section"])
    tab = str(p["tab"])
    desc = str(p["description"])
    rel_root = rel_root_for(slug)

    body_html, toc = enhance_body(str(p["body"]), rel_root)
    sidebar_html = build_sidebar(pages, slug, rel_root)

    toc_items = []
    for tag, hid, label in toc:
        cls = ' class="toc-h3"' if tag == "h3" else ""
        toc_items.append(f'<li{cls}><a href="#{html.escape(hid)}">{html.escape(label)}</a></li>')
    toc_html = (
        f'<aside class="toc-col" aria-label="On this page"><div class="toc-title">On this page</div>'
        f'<ul class="toc-list">{"".join(toc_items)}</ul></aside>'
        if toc_items
        else '<aside class="toc-col"></aside>'
    )

    prev_p = pages[idx - 1] if idx > 0 else None
    next_p = pages[idx + 1] if idx + 1 < len(pages) else None
    prev_card = (
        f'<a class="pager-link" href="{rel_root}{page_href(str(prev_p["slug"]))}">&larr; {html.escape(str(prev_p["title"]))}</a>'
        if prev_p
        else "<span></span>"
    )
    next_card = (
        f'<a class="pager-link" href="{rel_root}{page_href(str(next_p["slug"]))}">{html.escape(str(next_p["title"]))} &rarr;</a>'
        if next_p
        else "<span></span>"
    )

    nav_links = []
    for tid, tlabel, thref in TABS:
        cls = ' class="active"' if tid == tab else ""
        nav_links.append(f'<a href="{rel_root}{thref}"{cls}>{tlabel}</a>')
    nav_links.append(f'<a href="{TOUR_URL}">Tour</a>')
    nav_links.append('<span class="nav-sep" aria-hidden="true"></span>')
    for ename, eurl, is_current in ECOSYSTEM:
        if not is_current:
            nav_links.append(f'<a class="eco-link" href="{eurl}">{html.escape(ename)} &nearr;</a>')

    page_title = f"{NAME} — Model Checking for Python and TypeScript Specifications" if not slug else f"{title} — {NAME}"
    canonical_url = f"{SITE_URL}/" if not slug else f"{SITE_URL}/{slug}/"
    og_type = "website" if not slug else "article"
    if not slug:
        json_ld = {
            "@context": "https://schema.org",
            "@graph": [
                {
                    "@type": "WebSite",
                    "name": NAME,
                    "url": f"{SITE_URL}/",
                    "description": desc,
                },
                {
                    "@type": "SoftwareSourceCode",
                    "name": NAME,
                    "description": desc,
                    "url": f"{SITE_URL}/",
                    "codeRepository": REPO,
                    "programmingLanguage": LANGUAGE,
                    "license": "https://opensource.org/licenses/MIT",
                    "version": version,
                    "author": {"@type": "Person", "name": "Ju Lin"},
                },
            ],
        }
    else:
        json_ld = {
            "@context": "https://schema.org",
            "@graph": [
                {
                    "@type": "TechArticle",
                    "headline": title,
                    "description": desc,
                    "url": canonical_url,
                    "image": OG_IMAGE_URL,
                    "author": {"@type": "Person", "name": "Ju Lin"},
                    "publisher": {"@type": "Organization", "name": NAME, "url": f"{SITE_URL}/"},
                },
                {
                    "@type": "BreadcrumbList",
                    "itemListElement": [
                        {"@type": "ListItem", "position": 1, "name": "Home", "item": f"{SITE_URL}/"},
                        {"@type": "ListItem", "position": 2, "name": section},
                        {"@type": "ListItem", "position": 3, "name": title, "item": canonical_url},
                    ],
                },
            ],
        }
    json_ld_str = json.dumps(json_ld, ensure_ascii=False).replace("</", "<\\/")

    html_doc = f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{html.escape(page_title)}</title>
<meta name="description" content="{html.escape(desc)}">
<link rel="canonical" href="{html.escape(canonical_url)}">
<link rel="icon" type="image/svg+xml" href="{rel_root}assets/logo.svg">
<link rel="apple-touch-icon" sizes="180x180" href="{rel_root}assets/apple-touch-icon.png">
<link rel="manifest" href="{rel_root}manifest.webmanifest">
<meta name="theme-color" content="#ffffff" media="(prefers-color-scheme: light)">
<meta name="theme-color" content="#141413" media="(prefers-color-scheme: dark)">
<meta property="og:type" content="{og_type}">
<meta property="og:site_name" content="{NAME}">
<meta property="og:title" content="{html.escape(page_title)}">
<meta property="og:description" content="{html.escape(desc)}">
<meta property="og:url" content="{html.escape(canonical_url)}">
<meta property="og:image" content="{OG_IMAGE_URL}">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="{html.escape(f"{NAME}: {TAGLINE}")}">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:title" content="{html.escape(page_title)}">
<meta name="twitter:description" content="{html.escape(desc)}">
<meta name="twitter:image" content="{OG_IMAGE_URL}">
<script type="application/ld+json">{json_ld_str}</script>
<script>(function(){{try{{var t=localStorage.getItem("docs-theme");if(t)document.documentElement.setAttribute("data-theme",t);}}catch(_){{}}}})();</script>
<link rel="stylesheet" href="{rel_root}assets/docs.css">
</head>
<body data-root="{rel_root}">
<header class="site-header">
  <div class="header-inner">
    <div class="header-left">
      <button class="menu-toggle" id="menu-toggle" type="button" aria-label="Menu">&#9776;</button>
      <a class="brand" href="{rel_root}index.html">{LOGO_SVG}<span>{NAME}</span><span class="version-tag">{html.escape(version)}</span></a>
      <nav class="top-nav" aria-label="Primary navigation">
        {"".join(nav_links)}
      </nav>
    </div>
    <div class="header-right">
      <button class="search-trigger" id="search-trigger" type="button"><span>Search</span><kbd>&#8984;K</kbd></button>
      <button class="icon-btn" id="theme-toggle" type="button" title="Toggle theme" aria-label="Toggle theme">&#9790;</button>
      <a class="icon-btn" href="{REPO}" target="_blank" rel="noopener" title="GitHub" aria-label="GitHub">{GITHUB_SVG}</a>
    </div>
  </div>
</header>

<div class="sidebar-backdrop" id="sidebar-backdrop"></div>
<div class="layout">
  <nav class="sidebar" id="sidebar" aria-label="Documentation sidebar">
    {sidebar_html}
  </nav>

  <main class="content-col">
    <article class="content-inner">
      <div class="breadcrumbs">{html.escape(section)}</div>
      <h1>{html.escape(title)}</h1>
      {body_html}
      <nav class="page-pager" aria-label="Page pagination">
        {prev_card}
        {next_card}
      </nav>
    </article>
  </main>

  {toc_html}
</div>

<div class="search-backdrop" id="search-backdrop" role="dialog" aria-modal="true" aria-label="Search documentation">
  <div class="search-modal">
    <div class="search-input-wrap">
      <input class="search-input" id="search-input" type="search" placeholder="Search commands, verdicts, diagnostics..." autocomplete="off">
    </div>
    <div class="search-results" id="search-results"></div>
  </div>
</div>

<script src="{rel_root}assets/docs.js"></script>
</body>
</html>
"""

    plain = re.sub(r"<[^>]+>", " ", body_html)
    plain = re.sub(r"\s+", " ", plain).strip()
    search_entries = [
        {
            "kind": "page",
            "title": title,
            "section": section,
            "desc": desc,
            "url": page_href(slug),
            "text": f"{p.get('keywords', '')} {plain[:1200]}",
        }
    ]
    for _tag, hid, label in toc:
        search_entries.append(
            {
                "kind": "section",
                "title": label,
                "section": f"{section} / {title}",
                "desc": "",
                "url": f"{page_href(slug)}#{hid}",
                "text": label,
            }
        )
    return html_doc, search_entries


def verify_links(out_dir: Path) -> None:
    href_re = re.compile(r'href="([^"]+)"')
    broken = []
    for html_file in sorted(out_dir.rglob("*.html")):
        txt = html_file.read_text(encoding="utf-8")
        for m in href_re.finditer(txt):
            href = m.group(1)
            if href.startswith(("http://", "https://", "#", "mailto:", "data:")):
                continue
            target = href.split("#", 1)[0]
            if not target:
                continue
            resolved = (html_file.parent / target).resolve()
            if resolved.is_dir():
                resolved = resolved / "index.html"
            if not resolved.exists() and not (html_file.parent / target).exists():
                broken.append(f"{html_file.relative_to(out_dir)} -> {href}")
    if broken:
        raise SystemExit("Broken internal links:\n  " + "\n  ".join(broken))


def build(out_dir: Path) -> None:
    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)

    # The raw markdown docs, for llms.txt, and the images they show
    shutil.copytree(ROOT / "docs", out_dir, dirs_exist_ok=True)

    # Shared assets
    assets = out_dir / "assets"
    assets.mkdir(exist_ok=True)
    (assets / "docs.css").write_text(DOCS_CSS.strip() + "\n", encoding="utf-8")
    (assets / "docs.js").write_text(DOCS_JS.strip() + "\n", encoding="utf-8")

    # Render all documentation pages + build search index
    version = read_version()
    pages = build_pages(version)
    search_index: list[dict[str, str]] = []
    for i, page in enumerate(pages):
        doc_html, entries = render_page(pages, i, version)
        search_index.extend(entries)
        dest = out_dir / page_href(str(page["slug"]))
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(doc_html, encoding="utf-8")
    (assets / "search-index.json").write_text(json.dumps(search_index), encoding="utf-8")

    # GitHub Pages, icons & SEO discovery files
    (out_dir / "CNAME").write_text(f"{DOMAIN}\n", encoding="utf-8")
    (out_dir / ".nojekyll").write_text("", encoding="utf-8")
    shutil.copy2(ROOT / "docs" / "assets" / "logo.svg", out_dir / "favicon.svg")

    (out_dir / "robots.txt").write_text(
        f"User-agent: *\nAllow: /\n\nSitemap: {SITE_URL}/sitemap.xml\n",
        encoding="utf-8",
    )

    manifest = {
        "name": NAME,
        "short_name": NAME,
        "description": TAGLINE,
        "start_url": "/",
        "display": "browser",
        "background_color": "#ffffff",
        "theme_color": "#0e7490",
        "icons": [
            {"src": "/assets/logo.svg", "sizes": "any", "type": "image/svg+xml"},
            {"src": "/assets/apple-touch-icon.png", "sizes": "180x180", "type": "image/png"},
        ],
    }
    (out_dir / "manifest.webmanifest").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")

    sitemap_urls: list[tuple[str, str]] = []
    for page in pages:
        s = str(page["slug"])
        url = f"{SITE_URL}/" if not s else f"{SITE_URL}/{s}/"
        prio = "1.0" if not s else ("0.9" if s.startswith(("get-started/", "manual/")) else "0.8")
        sitemap_urls.append((url, prio))
    url_xml = "\n".join(f"  <url><loc>{html.escape(u)}</loc><priority>{prio}</priority></url>" for u, prio in sitemap_urls)
    (out_dir / "sitemap.xml").write_text(
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
        f"{url_xml}\n"
        "</urlset>\n",
        encoding="utf-8",
    )

    # llms.txt (LLM-friendly documentation index) and llms-full.txt (full markdown bundle)
    llms_lines = [
        f"# {NAME}",
        "",
        f"> {TAGLINE}",
        "",
        f"Full single-file reference: [{SITE_URL}/llms-full.txt]({SITE_URL}/llms-full.txt)",
        "",
        "## Documentation",
    ]
    for page in pages:
        s = str(page["slug"])
        url = f"{SITE_URL}/" if not s else f"{SITE_URL}/{s}/"
        llms_lines.append(f"- [{page['title']}]({url}): {page['description']}")
    llms_lines.extend(["", "## Machine-Readable Schemas"])
    for schema in sorted((ROOT / "docs" / "schemas").glob("*.json")):
        rel = schema.relative_to(ROOT / "docs").as_posix()
        llms_lines.append(f"- [{rel}]({SITE_URL}/{rel})")
    llms_lines.extend(["", "## Raw Markdown Reference"])
    for md in sorted((ROOT / "docs").rglob("*.md")):
        rel = md.relative_to(ROOT / "docs").as_posix()
        llms_lines.append(f"- [{rel}]({SITE_URL}/{rel})")
    llms_lines.extend(
        [
            "",
            "## Ecosystem",
            "- [Temporal Typing](https://temporal-typing.julin.ai/): Behavioural specification annotations for Python and TypeScript.",
            "- [Manyan](https://manyan.julin.ai/): Fast, embeddable TLA+ model checker in C11.",
            "",
        ]
    )
    (out_dir / "llms.txt").write_text("\n".join(llms_lines), encoding="utf-8")

    full_parts = [
        f"# {NAME} ({version})",
        "",
        f"> {TAGLINE}",
        "",
        f"Website: {SITE_URL}/",
        f"Repository: {REPO}",
        "",
    ]
    for rel in ["manual.md", "architecture.md", "testing.md", "trust.md", "benchmark.md", "roadmap.md"]:
        md_path = ROOT / "docs" / rel
        if md_path.is_file():
            full_parts.extend(["---", "", f"<!-- source: docs/{rel} -->", "", md_path.read_text(encoding="utf-8").strip(), ""])
    for schema in sorted((ROOT / "docs" / "schemas").glob("*.json")):
        rel = schema.relative_to(ROOT / "docs").as_posix()
        full_parts.extend(
            ["---", "", f"## Schema: `{rel}`", "", "```json", schema.read_text(encoding="utf-8").strip(), "```", ""]
        )
    (out_dir / "llms-full.txt").write_text("\n".join(full_parts), encoding="utf-8")

    verify_links(out_dir)
    print(f"Built {len(pages)} documentation pages into {out_dir} ({len(search_index)} search entries, {len(sitemap_urls)} sitemap URLs)")


if __name__ == "__main__":
    target = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_OUT
    build(target)
