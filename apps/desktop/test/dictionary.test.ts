// Every text people see goes through t() with a Turkish entry, and the
// Turkish dictionary holds nothing the app no longer says.

import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, resolve, sep } from "node:path";
import ts from "typescript";
import { describe, expect, it } from "vitest";
import { NAMED } from "../src/i18n";
import { tr } from "../src/locales/tr";

const root = resolve(import.meta.dirname, "..");
const repo = resolve(root, "../..");

function files(dir: string, keep: (path: string) => boolean): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "target" || name === "node_modules" ? [] : files(path, keep);
    return keep(path) ? [path] : [];
  });
}

const sources = files(join(root, "src"), (path) => /\.tsx?$/.test(path) && !path.includes(`${join("src", "locales")}`));

/** The functions whose arguments are dictionary keys, and which arguments. */
const KEYED: Record<string, number[]> = { t: [0], rich: [0], msg: [0], plural: [1, 2] };

/** The string literals an expression can be: itself, or either side of `a ? b : c`. */
function literals(node: ts.Expression): string[] {
  if (ts.isStringLiteralLike(node)) return [node.text];
  if (ts.isParenthesizedExpression(node)) return literals(node.expression);
  if (ts.isConditionalExpression(node)) return [...literals(node.whenTrue), ...literals(node.whenFalse)];
  return [];
}

const keys = new Map<string, string>();
const dynamic: string[] = [];
const strings = new Set<string>();

for (const path of sources) {
  const source = ts.createSourceFile(path, readFileSync(path, "utf8"), ts.ScriptTarget.Latest, true, path.endsWith("x") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
  // With `/` on Windows too, as the patterns below expect.
  const file = relative(root, path).split(sep).join("/");
  const visit = (node: ts.Node) => {
    if (ts.isStringLiteralLike(node)) strings.add(node.text);
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && node.expression.text in KEYED) {
      for (const index of KEYED[node.expression.text]) {
        const argument = node.arguments[index];
        if (!argument) continue;
        const found = literals(argument);
        const where = `${file}:${source.getLineAndCharacterOfPosition(node.getStart()).line + 1}`;
        if (found.length === 0) dynamic.push(`${where} ${argument.getText()}`);
        for (const key of found) keys.set(key, where);
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(source);
}

// What the backend says: its messages are in the Rust sources.
const rust = [join(root, "src-tauri", "src"), join(repo, "crates")]
  .flatMap((dir) => files(dir, (path) => path.endsWith(".rs")))
  .map((path) => readFileSync(path, "utf8"))
  .join("\n");

describe("the Turkish dictionary", () => {
  it("finds the app's texts", () => {
    expect(keys.size).toBeGreaterThan(400);
  });

  it("has an entry for every text passed to t(), rich(), msg(), or plural()", () => {
    const missing = [...keys].filter(([key]) => !(key in tr)).map(([key, where]) => `${where}  ${key}`);
    expect(missing).toEqual([]);
  });

  it("gets its keys as literals, so the check above sees them", () => {
    // t() and rich() pass their own argument on. A table's texts are marked
    // with msg() where they are written, and looked up here.
    const allowed = [
      /^src\/i18n\.ts:\d+ /,
      /^src\/rich\.tsx:\d+ /,
      / (modeNames|phaseName|measuringName|qualityWord)\[[\w.]+\]$/,
    ];
    expect(dynamic.filter((entry) => !allowed.some((pattern) => pattern.test(entry)))).toEqual([]);
  });

  it("has no entry the app or the backend no longer says", () => {
    const dead = Object.keys(tr).filter((key) => {
      if (keys.has(key) || strings.has(key)) return false;
      if (NAMED.includes(key)) return !key.split("{name}").every((part) => rust.includes(part));
      return !rust.includes(`"${key.replace(/"/g, '\\"')}"`);
    });
    expect(dead).toEqual([]);
  });

  it("fills in the same placeholders as the English text", () => {
    const names = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((match) => match[1]).sort();
    const uneven = Object.entries(tr).filter(([key, value]) => names(key).join() !== names(value).join());
    expect(uneven.map(([key]) => key)).toEqual([]);
  });

  it("uses only straight quotes, hyphens, and three periods", () => {
    const odd = Object.entries(tr).filter(([key, value]) => /[\u2018\u2019\u201C\u201D\u2013\u2026\u00AB\u00BB]/.test(key + value));
    expect(odd.map(([key]) => key)).toEqual([]);
  });

  it("puts no comma before ve or veya", () => {
    const odd = Object.values(tr).filter((value) => /, (ve|veya) /.test(value));
    expect(odd).toEqual([]);
  });
});
