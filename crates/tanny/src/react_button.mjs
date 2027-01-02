// `tanny check --plain` of a TSX component (docs/react.md): reads the file
// with TypeScript's parser, never running it, and writes as JSON the button
// each component returns: its state, and what its click handler sets.
//
//   node - FRONT-END FILE < react_button.mjs
//
// FRONT-END is temporal-typing's command, which says where its `typescript`
// is. What it does not read it refuses, naming the line.

import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";

const [frontEnd, file] = process.argv.slice(process.argv.indexOf("-") + 1 || 2);

function typescript() {
  try {
    let bin = frontEnd;
    if (!bin.includes(path.sep)) {
      bin = (process.env.PATH ?? "").split(path.delimiter).map((d) => path.join(d, bin)).find((p) => fs.existsSync(p)) ?? bin;
    }
    return createRequire(fs.realpathSync(bin))("typescript");
  } catch {
    console.error("no-front-end tanny reads TypeScript with temporal-typing's front-end, and finds none: npm install temporal-typing, or name its command in TANNY_TYPESCRIPT");
    process.exit(2);
  }
}
const ts = typescript();

const program = ts.createProgram({ rootNames: [file], options: { jsx: ts.JsxEmit.Preserve, noEmit: true, noResolve: true, types: [] } });
const sf = program.getSourceFile(file);

class Refusal extends Error {
  constructor(node, message) {
    super(message);
    this.node = node;
  }
}
const refuse = (node, message) => {
  throw new Refusal(node, message);
};
const lineOf = (node) => sf.getLineAndCharacterOfPosition(node.getStart(sf)).line + 1;
const words = (node) => node.getText(sf).replace(/\s+/g, " ").replace(/;$/, "");
const skip = (e) => {
  while (ts.isParenthesizedExpression(e)) e = e.expression;
  return e;
};
const isFunction = (n) => ts.isArrowFunction(n) || ts.isFunctionExpression(n) || ts.isFunctionDeclaration(n);
const uppercase = (name) => /^[A-Z]/.test(name);

/** Whole numbers a JavaScript number holds exactly however they add up. */
const LIMIT = 2 ** 31;

/**
 * The names in scope (each the kind of value it is) inside `fn`: those around it, then what `fn`
 * binds, which hides them as in JavaScript: its own name, then its parameters, of kind `parameter`.
 */
function inside(outer, fn, parameter) {
  const names = new Map(outer);
  if (fn.name) names.set(fn.name.text, "local");
  for (const p of fn.parameters) {
    if (!ts.isIdentifier(p.name)) refuse(p, "a destructured parameter is not read");
    if (p.initializer) refuse(p, `the default value of ${p.name.text} is not read`);
    names.set(p.name.text, parameter);
  }
  return names;
}

/** The expression as a tree of whole numbers, `names` (each a kind of value), `+` and `-`. */
function expression(e, names) {
  e = skip(e);
  if (ts.isNumericLiteral(e) && Number.isInteger(Number(e.text)) && Number(e.text) < LIMIT) return { int: Number(e.text) };
  if (ts.isPrefixUnaryExpression(e) && e.operator === ts.SyntaxKind.MinusToken && ts.isNumericLiteral(e.operand)) {
    return { int: -expression(e.operand, names).int };
  }
  if (ts.isIdentifier(e) && names.has(e.text)) {
    const kind = names.get(e.text);
    if (kind === "captured-in-updater") refuse(e, `${e.text} is captured by an updater: write the updater's argument`);
    if (kind === "local") refuse(e, `${e.text} is bound by the function, not the state: its value is not read`);
    return { var: kind };
  }
  if (ts.isBinaryExpression(e) && [ts.SyntaxKind.PlusToken, ts.SyntaxKind.MinusToken].includes(e.operatorToken.kind)) {
    return { op: e.operatorToken.getText(sf), left: expression(e.left, names), right: expression(e.right, names) };
  }
  return refuse(e, `${words(e)} is not read: a whole number, the state, + and - are`);
}

/** The body of a function as its statements, or an arrow's expression. */
function statements(fn) {
  if (fn.modifiers?.some((m) => m.kind === ts.SyntaxKind.AsyncKeyword) || fn.asteriskToken) refuse(fn, "an async or generator function is not read");
  if (!fn.body) refuse(fn, "a function with no body is not read");
  return ts.isBlock(fn.body) ? [...fn.body.statements] : [fn.body];
}

/** Refuses a statement that declares the name of the state or of its setter: its use there is not the state's. */
function declaring(s, state) {
  const bound = (n) => (ts.isVariableDeclaration(n) || ts.isBindingElement(n) || ts.isParameter(n) || ts.isFunctionLike(n) || ts.isClassDeclaration(n) ? n.name : undefined);
  const find = (n) => {
    const name = bound(n);
    if (name && ts.isIdentifier(name) && [state.name, state.setter].includes(name.text)) refuse(n, `${name.text} is declared in the handler, not the state's or its setter's: it is not read`);
    ts.forEachChild(n, find);
  };
  find(s);
}

/** What a click does: each call of the setter, in order. */
function handler(fn, state) {
  const names = inside(new Map([[state.name, "state"], [state.setter, "setter"]]), fn, "local");
  const updates = [];
  for (const s of statements(fn)) {
    const call = skip(ts.isExpressionStatement(s) ? s.expression : s);
    const callee = ts.isCallExpression(call) && ts.isIdentifier(call.expression) ? call.expression.text : undefined;
    if (names.get(callee) === "local") refuse(s, `${callee} is bound by the function, not the setter: a call of it is not read`);
    if (callee !== state.setter || call.arguments.length !== 1) {
      declaring(s, state);
      refuse(s, `${words(s)} is not read: a handler calls ${state.setter}(...) and nothing else`);
    }
    const arg = skip(call.arguments[0]);
    const at = { line: lineOf(call), text: words(call) };
    if (isFunction(arg)) {
      if (arg.parameters.length !== 1) refuse(arg, "an updater takes one argument");
      const [only, ...more] = statements(arg);
      const value = ts.isReturnStatement(only) ? only.expression : ts.isStatement(only) ? undefined : only;
      if (more.length > 0 || !value) refuse(arg, "an updater is one expression");
      const captured = new Map([...names].map(([name, kind]) => [name, kind === "state" ? "captured-in-updater" : kind]));
      updates.push({ ...at, update: expression(value, inside(captured, arg, "argument")) });
    } else {
      updates.push({ ...at, set: expression(arg, names) });
    }
  }
  return updates;
}

/** The component's state, and the button it returns. */
function component(name, fn, react) {
  if (fn.parameters.length > 0) refuse(fn.parameters[0], "props are not read: a component takes no argument");
  let state;
  const handlers = new Map();
  const declare = (id, fn) => {
    if (handlers.has(id.text)) refuse(id, `${id.text} is declared twice in the component`);
    handlers.set(id.text, fn);
  };
  let button;
  const body = statements(fn);
  for (const [i, s] of body.entries()) {
    const declared = ts.isVariableStatement(s) && s.declarationList.declarations.length === 1 ? s.declarationList.declarations[0] : undefined;
    const init = declared?.initializer && skip(declared.initializer);
    if (ts.isReturnStatement(s) && i === body.length - 1 && s.expression) {
      button = s.expression;
    } else if (ts.isFunctionDeclaration(s) && s.name) {
      declare(s.name, s);
    } else if (init && ts.isIdentifier(declared.name) && isFunction(init)) {
      declare(declared.name, init);
    } else if (ts.isExpressionStatement(s) && ts.isCallExpression(skip(s.expression)) && /^use[A-Z]/.test(skip(s.expression).expression.getText(sf))) {
      refuse(s, `the hook ${skip(s.expression).expression.getText(sf)} is not read: only useState is`);
    } else if (init && ts.isCallExpression(init) && ts.isIdentifier(init.expression) && /^use[A-Z]/.test(init.expression.text)) {
      if (init.expression.text === "useState" && !react.useState) refuse(s, 'useState is not imported from "react"');
      if (init.expression.text !== react.useState) refuse(s, `the hook ${init.expression.text} is not read: only useState is`);
      if (state) refuse(s, "a second useState is not read: a component has one state");
      const pattern = declared.name;
      if (!ts.isArrayBindingPattern(pattern) || pattern.elements.length !== 2 || !pattern.elements.every((e) => ts.isBindingElement(e) && ts.isIdentifier(e.name) && !e.initializer)) {
        refuse(s, "useState is read as const [state, setState] = useState(0)");
      }
      if (init.arguments.length !== 1) refuse(s, "useState takes its initial value");
      const [value, setter] = pattern.elements.map((e) => e.name.text);
      state = { name: value, setter, initial: expression(init.arguments[0], new Map()).int, line: lineOf(s) };
    } else {
      refuse(s, `${words(s).slice(0, 60)} is not read: a component is its useState, its handlers and the button it returns`);
    }
  }
  if (!state) refuse(fn, `${name} has no useState: there is no state to set`);
  for (const [bound, handler] of handlers) {
    if ([state.name, state.setter, react.useState].includes(bound)) refuse(handler, `${bound} is declared again in the component: it is not the one useState gives`);
  }
  if (state.name === state.setter) refuse(fn, `${state.name} names both the state and its setter`);
  if (!button) refuse(fn, `${name} does not end by returning a button`);
  button = skip(button);
  const opening = ts.isJsxElement(button) ? button.openingElement : button;
  if (!ts.isJsxElement(button) && !ts.isJsxSelfClosingElement(button)) refuse(button, `${name} returns ${words(button).slice(0, 40)}, not a button`);
  if (opening.tagName.getText(sf) !== "button") refuse(opening, `<${opening.tagName.getText(sf)}> is not read: a component returns a <button>`);
  for (const child of ts.isJsxElement(button) ? button.children : []) {
    const shown = ts.isJsxExpression(child) && child.expression && ts.isIdentifier(child.expression) && child.expression.text === state.name;
    if (!ts.isJsxText(child) && !shown) refuse(child, `${words(child)} is not read: a button holds text and {${state.name}}`);
  }
  const props = opening.attributes.properties;
  const onClick = props.find((p) => ts.isJsxAttribute(p) && p.name.text === "onClick");
  for (const p of props) if (p !== onClick) refuse(p, `${words(p)} is not read: a button has an onClick and nothing else`);
  const given = onClick?.initializer && ts.isJsxExpression(onClick.initializer) && onClick.initializer.expression && skip(onClick.initializer.expression);
  if (!given) refuse(opening, "the button has no onClick={...}");
  const fnOfClick = ts.isIdentifier(given) ? handlers.get(given.text) : isFunction(given) ? given : undefined;
  if (!fnOfClick) refuse(given, `${words(given)} is not read: onClick is a function written there or declared in the component`);
  return { name, line: lineOf(fn.name ?? fn), state, handler: { line: lineOf(fnOfClick), updates: handler(fnOfClick, state) } };
}

const react = { useState: undefined, line: undefined };
for (const s of sf.statements) {
  if (ts.isImportDeclaration(s) && s.moduleSpecifier.text === "react" && s.importClause?.namedBindings && ts.isNamedImports(s.importClause.namedBindings)) {
    for (const e of s.importClause.namedBindings.elements) {
      if ((e.propertyName ?? e.name).text === "useState" && !e.isTypeOnly && !s.importClause.isTypeOnly) [react.useState, react.line] = [e.name.text, lineOf(s)];
    }
  }
}

const out = { errors: [], imported: react.line, components: [] };
for (const d of program.getSyntacticDiagnostics(sf)) {
  out.errors.push({ line: sf.getLineAndCharacterOfPosition(d.start ?? 0).line + 1, message: ts.flattenDiagnosticMessageText(d.messageText, "\n") });
}
const hasJsx = (n) => ts.isJsxElement(n) || ts.isJsxSelfClosingElement(n) || ts.isJsxFragment(n) || ts.forEachChild(n, hasJsx) === true;
const declared = sf.statements.flatMap((s) => {
  if (ts.isFunctionDeclaration(s) && s.name) return [[s.name.text, s]];
  if (!ts.isVariableStatement(s)) return [];
  return s.declarationList.declarations.flatMap((d) => (ts.isIdentifier(d.name) && d.initializer && isFunction(skip(d.initializer)) ? [[d.name.text, skip(d.initializer)]] : []));
});
if (out.errors.length === 0) {
  for (const [name, fn] of declared.filter(([name, fn]) => uppercase(name) && hasJsx(fn))) {
    try {
      out.components.push(component(name, fn, react));
    } catch (e) {
      if (!(e instanceof Refusal)) throw e;
      out.components.push({ name, line: lineOf(fn.name ?? fn), refusal: { line: lineOf(e.node), message: e.message } });
    }
  }
}
console.log(JSON.stringify(out));
