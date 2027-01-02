#!/usr/bin/env node
// `tanny check --plain` of TypeScript against Node (docs/plain.md).
//
//     node tests/plain_reference.mjs TANNY [--runs N] [--seed S]
//     node tests/plain_reference.mjs graph FILE.ts
//
// Each file of tests/plain/ (`.ts`), then N random modules, is run by Node:
// every exported function, or public method of an exported class, with every
// argument its types give, from every state reached, each state by calling
// the module again from the start. It reads none of Tanny's rules of what is
// state or an action. Tanny's verdict must be Node's, with its state count on
// a PASS and its shortest trace's length on a FAIL, or an ERROR that refuses
// the code. Then random call sequences of the module, as Node runs them, are
// checked by `tanny check --trace` to be behaviors of Tanny's model.
//
// `graph` prints what Node finds of a module: its initial state, and for
// each state reached the calls that change it and the state each leads to.

import { execFile } from "node:child_process";
import { createRequire } from "node:module";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const FRONT_END = path.join(ROOT, "tests/temporal-typing/typescript/dist/src/cli.js");
const require = createRequire(FRONT_END);
const ts = require("typescript");
const READER = path.join(ROOT, "crates/tanny/src/plain_typescript.mjs");
const REFUSALS = new Set(["timeout", "memory", "unsupported", "missing-domain", "missing-type", "no-actions", "unknown-name", "bad-arity", "no-init"]);
const MAX_STATES = 400;

// ---------------------------------------------------------------------------
// What a module offers to call: read from its types, as Python's hints are
// ---------------------------------------------------------------------------

/** The values a type annotation gives, or `undefined` where it gives none to call with. */
function domain(node) {
  const K = ts.SyntaxKind;
  if (node === undefined) return undefined;
  if (node.kind === K.BooleanKeyword) return [false, true];
  if (node.kind === K.UndefinedKeyword) return [undefined];
  if (ts.isLiteralTypeNode(node)) {
    const l = node.literal;
    if (l.kind === K.TrueKeyword) return [true];
    if (l.kind === K.FalseKeyword) return [false];
    if (ts.isNumericLiteral(l)) return [Number(l.text)];
    if (ts.isStringLiteral(l)) return [l.text];
    if (l.kind === K.NullKeyword) return undefined;
    if (ts.isPrefixUnaryExpression(l)) return [-Number(l.operand.text)];
    return undefined;
  }
  if (ts.isUnionTypeNode(node)) {
    const parts = node.types.map(domain);
    return parts.includes(undefined) && node.types.some((t) => !ts.isLiteralTypeNode(t) && t.kind !== K.UndefinedKeyword) ? undefined : parts.flat();
  }
  if (ts.isParenthesizedTypeNode(node)) return domain(node.type);
  return undefined;
}

/** The ints or strings the module writes in an array or a Set, and one of the type that it does not, for a parameter no type bounds.
 *  Calling with that one must change nothing where Tanny takes the written ones for the domain. */
function probed(node, sf) {
  const written = [];
  const look = (n) => {
    if (ts.isArrayLiteralExpression(n)) for (const e of n.elements) if (ts.isNumericLiteral(e) || ts.isStringLiteral(e)) written.push(ts.isNumericLiteral(e) ? Number(e.text) : e.text);
    ts.forEachChild(n, look);
  };
  for (const s of sf.statements) if (ts.isVariableStatement(s)) look(s);
  const kind = node?.kind === ts.SyntaxKind.NumberKeyword ? "number" : node?.kind === ts.SyntaxKind.StringKeyword ? "string" : undefined;
  if (!written.length || new Set(written.map((x) => typeof x)).size !== 1 || typeof written[0] !== kind) throw new Error("no domain");
  return [...new Set(written)].concat(kind === "number" ? [-1] : ["\0outside"]);
}

/** Each model of a module: its name, and its calls: [name, args]. */
function models(source, file) {
  const sf = ts.createSourceFile(file, source, ts.ScriptTarget.ESNext, true);
  const product = (lists) => lists.reduce((acc, vs) => acc.flatMap((a) => vs.map((v) => [...a, v])), [[]]);
  const callsOf = (fns) =>
    fns.flatMap((f) => {
      const lists = f.parameters.map((p) => domain(p.type) ?? probed(p.type, sf));
      return product(lists).map((args) => [f.name.text, args]);
    });
  const exported = (n) => (ts.getCombinedModifierFlags(n) & ts.ModifierFlags.Export) !== 0;
  const fns = sf.statements.filter((s) => ts.isFunctionDeclaration(s) && exported(s) && s.body);
  const classes = sf.statements.filter((s) => ts.isClassDeclaration(s) && exported(s));
  const names = sf.statements.filter(ts.isVariableStatement).flatMap((s) => s.declarationList.declarations.map((d) => d.name.text));
  const stem = path.basename(file).replace(/\.ts$/, "");
  const found = [];
  if (fns.length || !classes.length) found.push({ name: stem, cls: undefined, calls: callsOf(fns), names });
  for (const c of classes) {
    const methods = c.members.filter((m) => ts.isMethodDeclaration(m) && !(ts.getCombinedModifierFlags(m) & (ts.ModifierFlags.Private | ts.ModifierFlags.Protected)));
    found.push({ name: c.name.text, cls: c.name.text, calls: callsOf(methods), names: [] });
  }
  return found;
}

// ---------------------------------------------------------------------------
// Running it
// ---------------------------------------------------------------------------

const ENCODE = `
const __enc = (v) => {
  if (v === undefined) return { undefined: 1 };
  const kind = Object.prototype.toString.call(v); // structuredClone makes its values in Node's own realm
  if (kind === "[object Set]") return { set: [...v].map(__enc).sort((a, b) => JSON.stringify(a).localeCompare(JSON.stringify(b))) };
  if (kind === "[object Map]") return { map: [...v].map(([k, x]) => [__enc(k), __enc(x)]).sort((a, b) => JSON.stringify(a).localeCompare(JSON.stringify(b))) };
  if (Array.isArray(v)) return { seq: v.map(__enc) };
  if (v !== null && typeof v === "object") return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, __enc(x)]));
  return v;
};
`;

/** A library function is called, and the picks of the call have no value for it yet. */
class Need {
  constructor(values) {
    this.values = values;
  }
}
const LIB = { pick: undefined };
const picker = (picks) => {
  let i = 0;
  return (values) => {
    if (i < picks.length) return picks[i++];
    throw new Need(values);
  };
};

/** What the header's `Library:` says its imports return: `fancy.roll -> 0, 1, 2`, as the modules `require` finds them. */
function libraries(source) {
  const found = source.match(/Library:\s*\n((?:\s*\*\s+\S.*\n)+)/);
  const fakes = {};
  for (const line of found ? found[1].split("\n").filter((l) => l.includes("->")) : []) {
    const [q, values] = line.replace(/^\s*\*\s*/, "").split("->");
    const [from, name] = [q.trim().slice(0, q.trim().lastIndexOf(".")), q.trim().slice(q.trim().lastIndexOf(".") + 1)];
    const list = JSON.parse(`[${values}]`).map((v) => (v === null ? undefined : v));
    (fakes[from] ??= { __esModule: true })[name] = () => LIB.pick(list);
  }
  return fakes;
}

/** The module as a script that Node runs afresh for each call sequence. */
function compile(source, model) {
  const js = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } }).outputText;
  const state = model.cls ? `exports.__make = () => new ${model.cls}(); exports.__state = (o) => JSON.stringify(__enc(o));` : `exports.__state = () => JSON.stringify(__enc({ ${model.names.join(", ")} }));`;
  const script = new vm.Script(`${js}\n${ENCODE}\n${state}`);
  script.library = libraries(source);
  return script;
}

function start(script, model) {
  const real = createRequire(import.meta.url);
  const context = vm.createContext({ exports: {}, require: (name) => script.library[name] ?? (() => { try { return real(name); } catch { return {}; } })(), console: { log() {} }, structuredClone });
  script.runInContext(context);
  const ex = context.exports;
  const target = model.cls ? ex.__make() : ex;
  return { ex, target, state: () => ex.__state(model.cls ? target : undefined) };
}

/** What a call sequence does: the state after it, or "threw". */
function run(script, model, calls) {
  const m = start(script, model);
  for (const [name, args, picks = []] of calls) {
    LIB.pick = picker(picks);
    try {
      m.target[name](...args);
    } catch (e) {
      if (e instanceof Need) throw e;
      return "threw";
    }
  }
  return m.state();
}

/** What a call does after `path`, once for each way the library functions it calls may return: [picks, after]. */
function outcomes(script, model, path, call) {
  const out = [];
  const scripts = [[]];
  while (scripts.length) {
    const picks = scripts.pop();
    try {
      out.push([picks, run(script, model, [...path, [...call, picks]])]);
    } catch (e) {
      if (!(e instanceof Need)) throw e;
      for (const v of e.values) scripts.push([...picks, v]);
    }
  }
  return out;
}

/** Every state the calls reach, breadth first: [verdict, shortest failing depth or states, graph]. */
function explore(script, model) {
  const initial = run(script, model, []);
  const states = new Map([[initial, []]]); // state -> the calls that first reach it
  const edges = new Map([[initial, []]]);
  let level = [initial];
  let depth = 0;
  while (level.length) {
    depth += 1;
    const next = [];
    for (const before of level) {
      for (const call of model.calls) {
        for (const [picks, after] of outcomes(script, model, states.get(before), call)) {
          const path = [...states.get(before), [...call, picks]];
          if (after === "threw") return ["FAIL", depth, undefined];
          if (after === before) continue;
          edges.get(before).push([call, after]);
          if (!states.has(after)) {
            if (states.size === MAX_STATES) return ["ERROR", "endless", undefined];
            states.set(after, path);
            edges.set(after, []);
            next.push(after);
          }
        }
      }
    }
    level = next;
  }
  return ["PASS", states.size, { initial, states: [...states.keys()], edges: [...edges] }];
}

// ---------------------------------------------------------------------------
// Tanny against it
// ---------------------------------------------------------------------------

const env = { ...process.env, TANNY_TYPESCRIPT: FRONT_END };

/** A command's status, output and error, as `spawnSync` gives them, without holding the others up. */
function command(cmd, args, { timeout = 60, input } = {}) {
  return new Promise((resolve) => {
    const child = execFile(cmd, args, { encoding: "utf8", env, timeout: timeout * 1000, maxBuffer: 1 << 26 }, (error, stdout, stderr) => {
      resolve({ status: error ? (typeof error.code === "number" ? error.code : null) : 0, stdout, stderr, error: error && typeof error.code !== "number" ? error : undefined });
    });
    child.stdin.end(input);
  });
}
const tanny = (exe, args, timeout) => command(exe, args, { timeout });

/** The variables that differ between the states reached: what a trace of the module may give. */
function varying(graph) {
  const seen = graph.states.map((s) => JSON.parse(s));
  return Object.keys(seen[0] ?? {}).filter((k) => seen.some((s) => JSON.stringify(s[k]) !== JSON.stringify(seen[0][k])));
}

/** A value as Temporal IR holds it (docs/ir.md §2). */
function ir(v) {
  if (v === null || typeof v !== "object") return v;
  if (v.undefined) return null;
  if (v.set) return { set: v.set.map(ir) };
  if (v.seq) return { seq: v.seq.map(ir) };
  if (v.map) return { map: v.map.map(([k, x]) => [ir(k), ir(x)]) };
  return v;
}

/** Random call sequences, each as a trace of the states it reaches. */
function walks(script, model, graph, rng, dir) {
  const names = varying(graph);
  const lines = [];
  for (let w = 0; w < 3; w++) {
    const calls = [];
    const logged = [];
    const m = start(script, model);
    LIB.pick = (values) => values[Math.floor(rng() * values.length)];
    let last = m.state();
    logged.push(last);
    for (let i = 0; i < 10; i++) {
      const [name, args] = model.calls[Math.floor(rng() * model.calls.length)];
      calls.push([name, args]);
      m.target[name](...args);
      const now = m.state();
      if (now !== last) logged.push(now);
      last = now;
    }
    lines.push(logged.map((s) => JSON.stringify(Object.fromEntries(names.map((n) => [n, ir(JSON.parse(s)[n])])))).join("\n"));
  }
  return lines.map((text, i) => {
    const p = path.join(dir, `walk${i}.ndjson`);
    fs.writeFileSync(p, `${text}\n`);
    return p;
  });
}

/** What Tanny gets wrong of the module at `file`, and its verdict. */
async function differs(exe, file, rng) {
  const source = fs.readFileSync(file, "utf8");
  let refs;
  let found;
  try {
    found = models(source, file);
    refs = new Map(found.map((m) => [m.name, explore(compile(source, m), m)]));
  } catch (e) {
    // no values to call with: Tanny must refuse it
    if (e.message !== "no domain") return [`the reference cannot run it: ${e.stack}`, "CRASH"];
    refs = new Map([[path.basename(file).replace(/\.ts$/, ""), ["ERROR", "no domain", 0]]]);
  }
  const endless = [...refs.values()].some((r) => r[1] === "endless");
  const done = await tanny(exe, ["check", "--plain", "--json", "--memory", "1G", "--timeout", endless ? "2" : "15", file], 30);
  if (done.error || ![0, 1, 2].includes(done.status) || !done.stdout.trim()) return [`exit ${done.status}: ${done.stderr?.slice(-1500)} ${done.error ?? ""}`, "CRASH"];
  const report = JSON.parse(done.stdout);
  if (!report.verdicts.length) return [`no verdict: ${JSON.stringify(report)}`, "NONE"];
  let summary = "";
  const stem = path.basename(file).replace(/\.ts$/, "");
  for (const got of report.verdicts) {
    const { verdict, kind } = got;
    const said = verdict + (kind ? ` ${kind}` : "");
    if (verdict === "ERROR") {
      if (endless && kind === "timeout") {
        summary ||= "endless";
        continue;
      }
      const why = got.detail.split("\n")[0].replace(/^.*?\.ts:\d+:(\d+:)? */, "").replace(/\b(xs|ys|s|n|flag|who|k)\b/g, "_");
      if (!summary.startsWith("FAIL") || got.model === stem) summary = `${said}: ${why.slice(0, 110)}`;
      if (REFUSALS.has(kind)) continue;
      return [`${said}: ${got.detail.slice(0, 600)}`, said];
    }
    const ref = refs.get(got.model);
    if (!ref) return [`unexpected model ${got.model} (Node had ${[...refs.keys()]})`, said];
    const [want, n, graph] = ref;
    if (n === "endless") {
      if (verdict === "PASS" && Number(got.detail.split(" states")[0]) < MAX_STATES) return [`Node had ${MAX_STATES} states and more, Tanny ${got.detail}`, "endless"];
      summary ||= "endless";
      continue;
    }
    const node = `Node ${want} at ${n}`;
    if (want !== verdict) return [`${got.model}: ${node}, Tanny ${said}: ${got.detail.slice(0, 600)}`, said];
    if (want === "PASS" && Number(got.detail.split(" states")[0]) !== n) return [`${got.model}: ${node} states, Tanny ${got.detail}`, said];
    // a trace lists the states reached: a call that throws reaches none
    if (want === "FAIL" && got.trace.length !== n) return [`${got.model}: ${node} steps, Tanny ${got.trace.length}: ${got.trace}`, said];
    // the trace ends in the call that fails, which Node runs to the same failure: but a failure found with a value a library call may give is not the real program's
    if (want === "FAIL" && got.failing && Object.keys(libraries(source)).length === 0) {
      const last = (await tanny(exe, ["check", "--plain", "--replay", "-m", got.model, "--timeout", "15", file], 60)).stdout.trim().split("\n").pop();
      if (!last.startsWith("reproduced")) return [`${got.model}: ${node}, Tanny's call ${got.failing} in ${got.trace}: ${last}`, said];
    }
    if (want === "PASS" && graph.states.length > 1) {
      const bad = await validated(exe, file, found.find((m) => m.name === got.model), graph, rng);
      if (bad) return [`${got.model}: ${bad}`, "trace"];
    }
    if (got.model === stem || !summary || (verdict === "FAIL" && !summary.startsWith("FAIL"))) summary = said;
  }
  return [undefined, summary];
}

/** Whether Tanny's model has the behaviors Node showed: each random call sequence of the module, as a trace. */
async function validated(exe, file, model, graph, rng) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "walk-"));
  try {
    const script = compile(fs.readFileSync(file, "utf8"), model);
    const read = await command("node", ["--input-type=module", "-", FRONT_END, file], { input: fs.readFileSync(READER) });
    const document = path.join(dir, "model.json");
    fs.writeFileSync(document, read.stdout);
    for (const walk of walks(script, model, graph, rng, dir)) {
      const got = await tanny(exe, ["check", "--json", "-m", model.name, "--trace", walk, document]);
      const verdict = JSON.parse(got.stdout || "{}").verdicts?.[0];
      if (verdict?.verdict !== "PASS") return `Node ran calls that Tanny's model has no behavior for: ${fs.readFileSync(walk, "utf8")}${verdict?.detail ?? got.stderr}`;
    }
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
  return undefined;
}

// ---------------------------------------------------------------------------
// Random modules
// ---------------------------------------------------------------------------

const VALUES = { n: "0", flag: "false", xs: "[]", ys: "[0]", s: "new Set<number>()", who: "undefined" };
const DECLS = {
  n: "let n = 0;",
  flag: "let flag = false;",
  xs: "let xs: number[] = [];",
  ys: "const ys: number[] = [0];",
  s: "const s = new Set<number>();",
  who: "let who: number | undefined = undefined;",
};
const FIELDS = { n: "n = 0;", flag: "flag = false;", xs: "xs: number[] = [];", ys: "ys: number[] = [0];", s: "s = new Set<number>();", who: "who: number | undefined = undefined;" };
const STEPS = {
  n: ["n += 1", "n -= 1", "n = k", "n = xs.length", "n = s.size", "n++"],
  flag: ["flag = !flag", "flag = k === 1"],
  xs: ["xs.push(k)", "xs.pop()", "xs = []", "xs = [k]"],
  ys: ["ys.push(k)", "ys.pop()"],
  s: ["s.add(k)", "s.delete(k)", "s.clear()"],
  who: ["who = k", "who = undefined"],
};
// what shares a value, or is not read, chosen rarely: Tanny mostly refuses it
const HAZARDS = ["xs = ys", "xs[0] = k", "const zs = xs; zs.push(k)", "for (const i of [1]) { n = i }", "n = n / 2", "try { n = k } catch { n = 0 }"];
const GUARDS = ["n >= 2", "n < 0", "flag", "!flag", "xs.length >= 2", "ys.length >= 2", "s.has(k)", "who === undefined", "who === k", "xs.length === 0", "s.size >= 2"];
const CHECKS = ["n <= 1", "n >= 0", "xs.length <= 1", "ys.length <= 2", "s.size <= 1", "who !== 1", "n !== 2 || flag"];

const uses = (text) => Object.keys(VALUES).filter((n) => new RegExp(`\\b${n}\\b`).test(text));

function random(rng, klass) {
  const pick = (xs) => xs[Math.floor(rng() * xs.length)];
  const sample = (xs, k) => {
    const left = [...xs];
    const out = [];
    while (out.length < k) out.push(left.splice(Math.floor(rng() * left.length), 1)[0]);
    return out;
  };
  const names = sample(Object.keys(VALUES), 2 + Math.floor(rng() * 3));
  const ok = (text) => uses(text).every((n) => names.includes(n));
  const guarded = rng() < 0.15;
  const usesAssert = rng() < 0.3;
  const me = (text) => (klass ? text.replace(/\b(n|flag|xs|ys|s|who)\b/g, "this.$1") : text);
  const lines = [];
  if (!klass && usesAssert) lines.push('import assert from "node:assert";', "");
  if (guarded) lines.push("const KS = [0, 1];");
  if (klass) lines.push("export class Box {", ...names.map((n) => `  ${FIELDS[n]}`), "");
  else lines.push(...names.map((n) => DECLS[n]), "");
  if (!klass && rng() < 0.04) lines.push(pick(["xs.push(0);", "n = 1;", "console.log(1);"].filter(ok).concat(["console.log(1);"])), "");
  const param = guarded ? "k: number" : "k: 0 | 1";
  for (let i = 0; i < 1 + Math.floor(rng() * 3); i++) {
    const body = [];
    const guards = GUARDS.filter(ok);
    const steps = names.flatMap((n) => STEPS[n]).filter(ok);
    const hazards = HAZARDS.filter(ok);
    const checks = CHECKS.filter(ok);
    const reject = guards.length && rng() < 0.9 ? pick(guards) : undefined;
    const test = [guarded ? "!KS.includes(k)" : undefined, reject && me(reject)].filter(Boolean).join(" || ");
    if (test) body.push(`if (${test}) ${(guarded ? "return;" : pick(["return;", "return;", "return;", 'throw new Error("no");']))}`);
    for (let j = 0; j < 1 + Math.floor(rng() * 3); j++) body.push(`${me(pick(hazards.length && rng() < 0.06 ? hazards : steps))};`);
    if (checks.length && rng() < 0.35) {
      const c = me(pick(checks));
      body.push(!klass && usesAssert ? `assert(${c});` : `if (!(${c})) throw new Error("check");`);
    }
    if (klass) lines.push(`  act${i}(${param}) {`, ...body.map((b) => `    ${b}`), "  }", "");
    else lines.push(`export function act${i}(${param}) {`, ...body.map((b) => `  ${b}`), "}", "");
  }
  if (klass) lines.push("}");
  return `${lines.join("\n")}\n`;
}

/** A small deterministic random number generator: mulberry32. */
function generator(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// ---------------------------------------------------------------------------

async function main() {
  const args = process.argv.slice(2);
  if (args[0] === "graph") {
    const file = path.resolve(args[1]);
    const source = fs.readFileSync(file, "utf8");
    const out = models(source, file).map((m) => [m.name, explore(compile(source, m), m)[2]]);
    console.log(JSON.stringify(Object.fromEntries(out)));
    return 0;
  }
  const exe = path.resolve(args[0]);
  const opt = (name, fallback) => (args.includes(name) ? Number(args[args.indexOf(name) + 1]) : fallback);
  const [runs, seed] = [opt("--runs", 200), opt("--seed", 1)];
  let bad = 0;
  const tally = new Map();
  const files = fs.readdirSync(path.join(ROOT, "tests/plain")).filter((f) => f.endsWith(".ts")).sort();
  const rng = generator(seed);
  for (const f of files) {
    const file = path.join(ROOT, "tests/plain", f);
    const expected = fs.readFileSync(file, "utf8").match(/Expected:\s*\n\s*\*\s*(.+)/)?.[1].trim();
    const [why, got] = await differs(exe, file, rng);
    if (why || !got.startsWith(expected)) {
      bad += 1;
      console.log(`${f}: expected ${expected}. ${why ?? `Tanny says ${got}`}`);
    }
  }
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "plain-"));
  const sources = Array.from({ length: runs }, () => random(rng, rng() < 0.3));
  const queue = sources.map((source, i) => ({ source, i, file: path.join(dir, String(i), "model.ts") }));
  for (const { source, file } of queue) {
    fs.mkdirSync(path.dirname(file));
    fs.writeFileSync(file, source);
  }
  // Tanny and Node take a core each
  const results = [];
  let next = 0;
  await Promise.all(
    Array.from({ length: os.availableParallelism() }, async () => {
      while (next < queue.length) {
        const job = queue[next++];
        results.push([job, await differs(exe, job.file, generator(seed + job.i))]);
      }
    }),
  );
  for (const [{ source, i }, [why, got]] of results.sort((a, b) => a[0].i - b[0].i)) {
    tally.set(got, (tally.get(got) ?? 0) + 1);
    if (why) {
      bad += 1;
      if (bad <= 8) console.log(`--- random module ${i}, seed ${seed}: ${why}\n${source}`);
    }
  }
  fs.rmSync(dir, { recursive: true, force: true });
  for (const [k, n] of [...tally].sort((a, b) => b[1] - a[1]).slice(0, 20)) console.log(`${String(n).padStart(6)}  ${k}`);
  console.log(`${files.length} models, ${runs} random modules, ${bad} differ`);
  // a run that only refuses or only passes would say nothing
  const count = (v) => [...tally].filter(([k]) => k.startsWith(v)).reduce((a, [, n]) => a + n, 0);
  const few = ["PASS", "FAIL"].filter((v) => count(v) < runs / 10);
  if (count("ERROR") > runs / 4) few.push("real checks");
  if (few.length) console.log(`too few ${few.join(" and ")}`);
  return bad || few.length ? 1 : 0;
}

process.exitCode = await main();
