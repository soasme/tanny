// Run the module a FAIL was found in, as `tanny check --replay` does of a
// TypeScript one, and report as replay.py does:
//
//   node --input-type=module -e SCRIPT FRONT-END FILE MODEL KIND LINE < job.json
//
// The job is the calls, state names, exceptions the trace names and, of a
// property, the state its loop returns to, as JSON. FRONT-END is
// temporal-typing's command, which says where its `typescript` is.

import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { createRequire } from "node:module";

const [frontEnd, file, model, kind, line] = process.argv.slice(1);
const job = JSON.parse(fs.readFileSync(0, "utf8"));
const source = fs.readFileSync(file, "utf8");
const absolute = path.resolve(file);

const bin = frontEnd.includes(path.sep) ? frontEnd : (process.env.PATH ?? "").split(path.delimiter).map((d) => path.join(d, frontEnd)).find((p) => fs.existsSync(p)) ?? frontEnd;
const ts = createRequire(fs.realpathSync(bin))("typescript");
const tree = ts.createSourceFile(file, source, ts.ScriptTarget.ESNext, true);

const nodes = [];
(function walk(n) {
  nodes.push(n);
  ts.forEachChild(n, walk);
})(tree);
const lineOf = (n) => tree.getLineAndCharacterOfPosition(n.getStart(tree)).line + 1;

/** The local names of `node:assert`: a call of one throws an AssertionError. */
const asserts = new Set(["assert"]);
for (const n of nodes.filter(ts.isImportDeclaration)) {
  if (!/^(node:)?assert(\/strict)?$/.test(n.moduleSpecifier.text)) continue;
  const { name, namedBindings } = n.importClause ?? {};
  if (name) asserts.add(name.text);
  if (namedBindings && ts.isNamespaceImport(namedBindings)) asserts.add(namedBindings.name.text);
  if (namedBindings && ts.isNamedImports(namedBindings)) namedBindings.elements.forEach((e) => asserts.add(e.name.text));
}

/** What the statement on `line` throws: `throw new E(...)` an E, a call of `assert` an AssertionError. */
function thrownAt(line) {
  for (const n of nodes.filter((n) => lineOf(n) === Number(line))) {
    if (ts.isThrowStatement(n) && ts.isNewExpression(n.expression) && ts.isIdentifier(n.expression.expression)) return [n.expression.expression.text];
    if (ts.isCallExpression(n)) {
      let callee = n.expression;
      while (ts.isPropertyAccessExpression(callee)) callee = callee.expression;
      if (ts.isIdentifier(callee) && asserts.has(callee.text)) return ["AssertionError"];
    }
  }
  return [];
}

/** The parameters of the function or method `name`, in order. */
function parametersOf(name) {
  for (const n of nodes) {
    const found =
      (ts.isFunctionDeclaration(n) || ts.isMethodDeclaration(n)) && n.name?.text === name
        ? n
        : ts.isVariableDeclaration(n) && n.name.text === name && n.initializer && (ts.isArrowFunction(n.initializer) || ts.isFunctionExpression(n.initializer))
          ? n.initializer
          : undefined;
    if (found) return found.parameters.map((p) => p.name.getText(tree));
  }
  return [];
}

const raised = kind === "assertion" && line ? thrownAt(line) : job.raised;
const output = ts.transpileModule(source, { fileName: file, compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022, sourceMap: true } });
const script = new vm.Script(`${output.outputText}\nexports.__state = () => ({ ${job.variables.join(", ")} });`, { filename: absolute });

/** The line of the module a line of its JavaScript comes from, by the source map: `mappings` is, of each line, its segments of [column, source line], as VLQ. */
const B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const mapped = (() => {
  let sourceLine = 0;
  return JSON.parse(output.sourceMapText).mappings.split(";").map((group) => {
    let column = 0;
    return group.split(",").filter(Boolean).map((segment) => {
      const fields = [];
      let shift = 0;
      let value = 0;
      for (const c of segment) {
        const digit = B64.indexOf(c);
        value += (digit & 31) << shift;
        shift += 5;
        if (!(digit & 32)) {
          fields.push(value & 1 ? -(value >> 1) : value >> 1);
          [shift, value] = [0, 0];
        }
      }
      column += fields[0];
      sourceLine += fields[2] ?? 0;
      return [column, sourceLine + 1];
    });
  });
})();
const sourceLineOf = (line, column) => mapped[line - 1]?.findLast(([c]) => c <= column - 1)?.[1];
const real = createRequire(absolute);
const context = vm.createContext({ exports: {}, require: (name) => real(name), console, structuredClone });
console.log(`replay ${file}::${model}`);
try {
  script.runInContext(context);
} catch (e) {
  console.log(`not reproduced: the module raised ${e?.constructor?.name} at import: ${String(e?.message).split("\n")[0]}`);
  process.exit(1);
}
const exports = context.exports;
const isClass = typeof exports[model] === "function" && /^class\b/.test(Function.prototype.toString.call(exports[model]));
const self = isClass ? new exports[model]() : undefined;
const target = self ?? exports;

function show(v) {
  const kind = Object.prototype.toString.call(v);
  if (typeof v === "string") return JSON.stringify(v);
  if (typeof v === "bigint") return `${v}n`;
  if (kind === "[object Set]") return `Set {${[...v].map(show).join(", ")}}`;
  if (kind === "[object Map]") return `Map {${[...v].map(([k, x]) => `${show(k)} => ${show(x)}`).join(", ")}}`;
  if (Array.isArray(v)) return `[${v.map(show).join(", ")}]`;
  return String(v);
}

const state = () => {
  const values = isClass ? Object.fromEntries(job.variables.map((n) => [n, self[n]])) : exports.__state();
  return Object.fromEntries(Object.entries(values).map(([n, v]) => [n, show(v)]));
};
const shown = (values) => Object.entries(values).map(([n, v]) => `${n}=${v}`).join(", ");

/** `take(who="a", n=1)` as the method or function `take` is called, with its arguments in the order it declares them. */
function call(text) {
  const [, name, rest] = text.match(/^(\w+)\((.*)\)$/s);
  const given = {};
  let depth = 0;
  let quote = "";
  let from = 0;
  const cut = (to) => {
    const [, key, value] = rest.slice(from, to).match(/^\s*(\w+)\s*=\s*(.*?)\s*$/s) ?? [];
    if (key) given[key] = vm.runInContext(value, context);
  };
  for (let i = 0; i < rest.length; i++) {
    const c = rest[i];
    if (quote) {
      if (c === "\\") i++;
      else if (c === quote) quote = "";
    } else if (c === '"' || c === "'" || c === "`") quote = c;
    else if ("([{".includes(c)) depth++;
    else if (")]}".includes(c)) depth--;
    else if (c === "," && depth === 0) {
      cut(i);
      from = i + 1;
    }
  }
  cut(rest.length);
  return target[name](...parametersOf(name).map((p) => given[p]));
}

const typesOf = (e) => {
  const out = [];
  for (let p = e !== null && typeof e === "object" ? Object.getPrototypeOf(e) : undefined; p; p = Object.getPrototypeOf(p)) out.push(p.constructor?.name);
  return out;
};

const lines = source.split("\n");
const fail = (message) => {
  console.log(`not reproduced: ${message}`);
  process.exit(1);
};

let before = state();
const loopTo = job.loop_to;
let start;
for (const [i, text] of job.calls.map((c, i) => [i + 1, c])) {
  if (i === loopTo) {
    start = before;
    console.log(`  loop from state ${loopTo}: ${shown(start)}`);
  }
  try {
    call(text);
  } catch (e) {
    const at = String(e?.stack).split("\n").find((l) => l.includes(`${absolute}:`))?.match(/:(\d+):(\d+)\)?$/);
    const where = at && sourceLineOf(Number(at[1]), Number(at[2]));
    const type = typesOf(e)[0] ?? typeof e;
    console.log(`  ${i}. ${text}: ${type} ${String(e?.message ?? e).split("\n")[0]}`.trimEnd());
    if (where) console.log(`     ${file}:${where}: ${lines[where - 1].trim()}`);
    if (i < job.calls.length || kind === "property") fail(`${text} raised ${type}`);
    const differs = [];
    if (raised.length > 0 && !typesOf(e).some((t) => raised.includes(t))) differs.push(`the trace has ${raised.join(" or ")}, the call raised ${type}`);
    if (line && Number(line) !== where) differs.push(`the trace has line ${line}, the call raised at line ${where}`);
    if (differs.length > 0) fail(differs.join("; "));
    console.log(`reproduced: ${kind} at ${file}:${where}${raised.length > 0 ? "" : "; the trace names no exception"}`);
    process.exit(0);
  }
  const after = state();
  console.log(`  ${i}. ${text}: ${shown(Object.fromEntries(Object.entries(after).filter(([n, v]) => v !== before[n]))) || "unchanged"}`);
  before = after;
}
if (kind === "property") {
  if (loopTo > job.calls.length) {
    start = before;
    console.log(`  loop from state ${loopTo}: ${shown(start)}`);
  }
  if (shown(start) !== shown(before)) fail(`the loop ends in ${shown(before)}, not state ${loopTo}'s ${shown(start)}`);
  console.log(`reproduced: state ${loopTo} repeats`);
  process.exit(0);
}
fail(`the ${job.calls.length} calls raised nothing`);
