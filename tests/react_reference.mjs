#!/usr/bin/env node
// `tanny check --plain` of a TSX button against real React (docs/react.md).
//
//     node tests/react_reference.mjs TANNY [--runs N] [--seed S]
//
// Each component of tests/react/, then N random ones, is rendered by React
// 18.3.1 and by React 19.3.1 in jsdom, and clicked. It reads none of Tanny's
// rules of what is state: the count the button shows once React is done is
// the count Tanny says the click commits, in each version. A component of
// tests/react/refused/ is one Tanny must refuse, as `unsupported`: a name of
// the handler that hides the state or its setter is what it does not read.
// A random component whose handler has such a parameter may be refused, and
// if not, it is compared.

import { execFile } from "node:child_process";
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const FRONT_END = path.join(ROOT, "tests/temporal-typing/typescript/dist/src/cli.js");
const ts = createRequire(FRONT_END)("typescript");
const CONFORMANCE = path.join(ROOT, "tests/react-tla/tests/conformance");
const VERSIONS = JSON.parse(fs.readFileSync(path.join(CONFORMANCE, "versions.json"), "utf8")).react;

const args = process.argv.slice(2);
const flag = (name, fallback) => (args.includes(name) ? Number(args[args.indexOf(name) + 1]) : fallback);
const tanny = path.resolve(args[0]);
const runs = flag("--runs", 100);
const seed = flag("--seed", 1);

/** React of one version, with a jsdom to render in: what it makes of a component. */
function react(version) {
  const dir = path.join(CONFORMANCE, `react-${version}`);
  const load = createRequire(path.join(dir, "package.json"));
  const { window } = new (load("jsdom").JSDOM)("");
  const React = load("react");
  const { createRoot } = load("react-dom/client");
  return { dir, window, React, createRoot };
}

/** The count of the button after one click, once React has nothing left to do. */
async function clicked(source, component, { window, React, createRoot }) {
  // React reads the page from the globals, which are one version's at a time
  globalThis.window = window;
  globalThis.document = window.document;
  const { outputText } = ts.transpileModule(source, { compilerOptions: { jsx: ts.JsxEmit.React, module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2020 } });
  const exports = {};
  vm.runInNewContext(`(function (require, exports, React) { ${outputText} })`, { })(
    (name) => { if (name !== "react") throw new Error(name); return React; }, exports, React);
  const container = window.document.createElement("div");
  window.document.body.append(container);
  const root = createRoot(container);
  root.render(React.createElement(exports[component]));
  const settle = () => new Promise((r) => setTimeout(r, 30));
  await settle();
  const button = container.querySelector("button");
  const before = Number(button.textContent);
  // a click that throws, or renders what React refuses, is reported by React as uncaught: its answer
  try {
    button.dispatchEvent(new window.MouseEvent("click", { bubbles: true }));
  } catch {}
  await settle();
  const after = Number(container.querySelector("button")?.textContent);
  root.unmount();
  container.remove();
  return [before, after];
}

process.on("uncaughtException", () => {});

const sh = (file, argv, options) => new Promise((done) => execFile(file, argv, { maxBuffer: 1 << 24, ...options }, (error, stdout, stderr) => done({ error, stdout, stderr })));

/** What Tanny says of the component, with a React of `version` installed above it. */
async function said(source, version, home) {
  const dir = fs.mkdtempSync(path.join(home, "case-"));
  fs.symlinkSync(path.join(CONFORMANCE, `react-${version}`, "node_modules"), path.join(dir, "node_modules"));
  fs.writeFileSync(path.join(dir, "Case.tsx"), source);
  const { stdout } = await sh(tanny, ["check", "--plain", "--json", "Case.tsx"], { cwd: dir, env: { ...process.env, TANNY_TYPESCRIPT: FRONT_END } });
  return JSON.parse(stdout);
}

// ---------------------------------------------------------------------------
// Random components: a state, and a click that calls its setter a few times
// ---------------------------------------------------------------------------

function random(seed) {
  let x = seed >>> 0;
  return (n) => {
    x = (x + 0x6d2b79f5) >>> 0;
    let t = Math.imul(x ^ (x >>> 15), 1 | x);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return (((t ^ (t >>> 14)) >>> 0) % n);
  };
}

/** An expression of whole numbers and `name`, with + and -. */
function sum(rand, name) {
  const term = () => [String(rand(4)), ...(name ? [name, name] : [])][rand(name ? 6 : 1) % (name ? 3 : 1) === 0 ? 0 : 1 + rand(2)];
  let text = name && rand(4) > 0 ? name : term();
  for (let i = rand(3); i > 0; i--) text += ` ${"+-"[rand(2)]} ${rand(4)}`;
  return rand(5) === 0 ? `(${text})` : text;
}

function call(rand) {
  if (rand(2) === 0) return `setCount(${sum(rand, "count")});`;
  const param = ["a", "b", "c", "count", "setCount"][rand(5)];
  const body = sum(rand, param);
  return `setCount(${[`(${param}) => ${body}`, `${param} => ${body}`, `(${param}) => { return ${body}; }`, `function (${param}) { return ${body}; }`][rand(4)]});`;
}

function generated(seed) {
  const rand = random(seed);
  const calls = Array.from({ length: 1 + rand(4) }, () => call(rand));
  const initial = rand(9) - 3;
  const state = `const [count, setCount] = useState${rand(3) === 0 ? "<number>" : ""}(${initial < 0 ? `-${-initial}` : initial});`;
  const body = calls.join("\n    ");
  const parameter = ["", "", "e", "count", "setCount"][rand(5)];
  const handlers = [
    [``, `(${parameter}) => {\n    ${body}\n  }`],
    [`function click(${parameter}) {\n    ${body}\n  }\n  `, `click`],
    [`const click = (${parameter}) => {\n    ${body}\n  };\n  `, `click`],
    ...(calls.length === 1 ? [[``, `(${parameter}) => ${calls[0].slice(0, -1)}`]] : []),
  ][rand(3 + (calls.length === 1 ? 1 : 0))];
  const text = `import { useState } from "react";\n\nexport function Case() {\n  ${state}\n  ${handlers[0]}return <button onClick={${handlers[1]}}>{count}</button>;\n}\n`;
  return [text, parameter === "count" || parameter === "setCount"];
}

// ---------------------------------------------------------------------------

/** [name, source, refusal]: whether Tanny must refuse (true), may (null), or must not (false) */
const fixtures = (dir, refusal) =>
  fs.readdirSync(path.join(ROOT, dir)).filter((f) => f.endsWith(".tsx")).sort().map((f) => [f, fs.readFileSync(path.join(ROOT, dir, f), "utf8"), refusal]);
const cases = [
  ...fixtures("tests/react", false),
  ...fixtures("tests/react/refused", true),
  ...Array.from({ length: runs }, (_, i) => [`random ${seed + i}`, ...generated(seed + i).map((x, j) => (j ? (x ? null : false) : x))]),
];
const home = fs.mkdtempSync(path.join(os.tmpdir(), "react-reference-"));
const worlds = Object.fromEntries(VERSIONS.map((v) => [v, react(v)]));
let differ = 0;
let turn = Promise.resolve();
let next = 0;
async function worker() {
  while (next < cases.length) {
    const [name, source, refusal] = cases[next++];
    for (const version of VERSIONS) {
      const components = [...source.matchAll(/export function (\w+)/g)].map((m) => m[1]);
      const report = await said(source, version, home);
      for (const component of components) {
        const verdict = report.verdicts.find((v) => v.model === component);
        const [before, after] = await (turn = turn.then(() => clicked(source, component, worlds[version])));
        const model = verdict?.steps?.map((s) => Object.values(s.state)[0]);
        const refused = verdict?.kind === "unsupported";
        if (refusal === true ? !refused : refusal === false ? verdict?.verdict !== "PASS" : !refused && verdict?.verdict !== "PASS") {
          differ++;
          console.log(`DIFFER ${name} ${component} on React ${version}: Tanny ${verdict?.verdict} ${verdict?.kind} ${verdict?.detail}\n${source}`);
        } else if (verdict?.verdict === "PASS" && (model[0] !== before || model[1] !== after)) {
          differ++;
          console.log(`DIFFER ${name} ${component} on React ${version}: React shows ${before} then ${after}; Tanny ${verdict?.verdict} ${verdict?.detail} ${model}\n${source}`);
        }
      }
    }
  }
}
await Promise.all(Array.from({ length: 4 }, worker));
fs.rmSync(home, { recursive: true, force: true });
console.log(`${cases.length} files, ${differ} differ from React ${VERSIONS.join(" and ")}`);
process.exit(differ ? 1 : 0);
