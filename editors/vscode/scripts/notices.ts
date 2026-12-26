// Lists the license notices of the npm packages whose code is in the bundle that ships.
//
// - `node scripts/notices.ts` writes NOTICES.txt.
// - `node scripts/notices.ts --check` writes nothing, and fails when that file is out of date.
//
// The packages are the ones that Rolldown reads for the bundle, never the manifest's list, and the ones
// that those depend on, because a package may ship with code of its dependencies in it. The texts are copied, and never written from a license's name. The design document is
// `docs/design/license-notices.md`, "The extension's package has notices of its own".

import { existsSync, readFileSync, readdirSync, realpathSync, writeFileSync } from "node:fs";
import * as path from "node:path";

import { type OutputOptions, type Plugin, type RolldownOptions, rolldown } from "rolldown";

import config from "../rolldown.config.ts";

/** The id that Rolldown gives the helpers of its own that it writes into a bundle. */
const RUNTIME = "\0rolldown/runtime.js";

/** How the name of a file with a license text starts. The name of a module may start so too. */
const LICENSE_FILE = /^(third-?party-?)?(licen[cs]e|unlicense|copying|notice|copyright)/i;
const CODE = /\.([cm]?[jt]sx?|json|map|node|wasm)$/i;

interface Package {
  readonly name: string;
  readonly version: string;
  readonly license: string;
  /** The name of each text, and the text. It ends with one line feed. */
  readonly texts: readonly (readonly [string, string])[];
}

/**
 * The packages that may have another license than the ones `deny.toml` allows, each with the one it may
 * have. The maintainer approved each. `deny.toml` is for the crates, so they are not on its list.
 */
const EXCEPTIONS: ReadonlyMap<string, string> = new Map([
  ["@isaacs/nonrecursive-glob-match", "BlueOak-1.0.0"],
  ["minimatch", "BlueOak-1.0.0"],
  ["semver", "ISC"],
]);

/** The licenses that `deny.toml` lets a dependency have. It stops when it can't find the list. */
export function allowedLicenses(denyToml: string): ReadonlySet<string> {
  const lines = denyToml.split(/\r?\n/).map((line) => line.replace(/#.*/, ""));
  const start = lines.indexOf("[licenses]");
  const rest = start < 0 ? [] : lines.slice(start + 1);
  const end = rest.findIndex((line) => line.startsWith("["));
  const table = (end < 0 ? rest : rest.slice(0, end)).join("\n");
  const list = /^allow = \[([^\]]*)\]/m.exec(table)?.[1];
  const names = [...(list ?? "").matchAll(/"([^"]+)"/g)].map((match) => match[1] ?? "");
  if (names.length === 0) {
    throw new Error("deny.toml has no list `allow` under `[licenses]`");
  }
  return new Set(names);
}

/**
 * Whether an SPDX expression can be met with allowed licenses alone. `OR` needs one side and `AND`
 * both, and `AND` binds tighter. An exception, after `WITH`, is not on the list, so it is a no, and so
 * is anything that can't be read.
 */
export function isAccepted(expression: string, allowed: ReadonlySet<string>): boolean {
  const words = expression.match(/[()]|[^\s()]+/g) ?? [];
  let at = 0;
  let readable = true;
  const either = (): boolean => {
    let result = both();
    while (words[at] === "OR") {
      at += 1;
      result = both() || result;
    }
    return result;
  };
  const both = (): boolean => {
    let result = one();
    while (words[at] === "AND") {
      at += 1;
      result = one() && result;
    }
    return result;
  };
  const one = (): boolean => {
    const word = words[at];
    at += 1;
    if (word === "(") {
      const result = either();
      readable &&= words[at] === ")";
      at += 1;
      return result;
    }
    if (word === undefined || [")", "AND", "OR", "WITH"].includes(word)) {
      readable = false;
      return false;
    }
    return allowed.has(word);
  };
  const result = either();
  return result && readable && at === words.length;
}

/**
 * The folders of the packages that modules belong to, by the ids that the bundler gives them. The
 * extension's own modules, in `src/`, are none. A module from anywhere else stops the work, because its
 * license would go unseen.
 */
export function packageFolders(ids: readonly string[], extension: string): string[] {
  const folders = new Set<string>();
  for (const id of ids) {
    if (id === RUNTIME) {
      folders.add(path.join(extension, "node_modules", "rolldown"));
      continue;
    }
    // The package that a module belongs to is the innermost one.
    const match = /^(.*[\\/]node_modules[\\/](?:@[^\\/]+[\\/])?[^\\/]+)[\\/]/.exec(id);
    if (match?.[1] !== undefined) {
      folders.add(match[1]);
    } else if (!id.startsWith(path.join(extension, "src") + path.sep)) {
      throw new Error(`${JSON.stringify(id)} is bundled, and is in no npm package`);
    }
  }
  return [...folders];
}

/**
 * The folders, and those of every package that theirs depend on, however far down. A package may ship
 * one file that has its dependencies' code in it already, and the bundler names none of them then. That
 * can list more than the bundle holds, and never less. Rolldown's own are left out: its helpers alone are
 * in the bundle, and it ships the texts of what it takes in.
 */
export function withDependencies(folders: readonly string[], rolldownFolder: string): string[] {
  const found = new Set(folders.map((folder) => realpathSync(folder)));
  const own = existsSync(rolldownFolder) ? realpathSync(rolldownFolder) : undefined;
  // A set is walked to its end, also when it grows on the way.
  for (const folder of found) {
    if (folder === own) {
      continue;
    }
    const manifest = JSON.parse(readFileSync(path.join(folder, "package.json"), "utf8")) as {
      readonly dependencies?: Readonly<Record<string, string>>;
    };
    for (const name of Object.keys(manifest.dependencies ?? {})) {
      found.add(dependencyFolder(folder, name));
    }
  }
  return [...found];
}

/** The folder that Node finds a dependency in: the closest `node_modules` that has it. */
function dependencyFolder(from: string, name: string): string {
  for (let folder = from; ; folder = path.dirname(folder)) {
    const candidate = path.join(folder, "node_modules", name);
    if (existsSync(path.join(candidate, "package.json"))) {
      return realpathSync(candidate);
    }
    if (path.dirname(folder) === folder) {
      throw new Error(`${from} depends on ${name}, which is not installed`);
    }
  }
}

/** What a package says of itself, and every license text it ships. */
export function readPackage(folder: string, allowed: ReadonlySet<string>): Package {
  const manifest: unknown = JSON.parse(readFileSync(path.join(folder, "package.json"), "utf8"));
  const { name, version, license } = manifest as Readonly<Record<string, unknown>>;
  if (typeof name !== "string" || typeof version !== "string") {
    throw new Error(`${folder}: its package.json has no name or no version`);
  }
  if (
    typeof license !== "string" ||
    !(isAccepted(license, allowed) || EXCEPTIONS.get(name) === license)
  ) {
    throw new Error(
      `${name} ${version}: its license, ${JSON.stringify(license)}, is not one that deny.toml allows, and it is no exception`,
    );
  }
  const texts = readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isFile() && LICENSE_FILE.test(entry.name) && !CODE.test(entry.name))
    .map((entry) => [entry.name, text(path.join(folder, entry.name))] as const);
  if (texts.length === 0) {
    throw new Error(`${name} ${version} ships no license text`);
  }
  return { name, version, license, texts: texts.sort(([a], [b]) => compare(a, b)) };
}

/** A text with no byte-order mark, with line feeds, and with one line feed at its end. */
function text(file: string): string {
  // A decoder that is told to be fatal throws for what is not UTF-8. It drops a byte-order mark.
  const raw = new TextDecoder("utf-8", { fatal: true }).decode(readFileSync(file));
  if (raw.trim() === "") {
    throw new Error(`${file} is empty`);
  }
  return `${raw.replace(/\r\n?/g, "\n").replace(/\n+$/, "")}\n`;
}

/** The order of two names by their code units, which no language of the machine changes. */
function compare(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

/** The order of two versions by their numbers, so that 1.10.0 comes after 1.9.0. */
function compareVersions(a: string, b: string): number {
  const [left, right] = [a, b].map((version) => version.split(/[-+]/)[0]?.split(".").map(Number));
  for (const [index, number] of (left ?? []).entries()) {
    const other = right?.[index] ?? 0;
    if (number !== other) {
      return number - other;
    }
  }
  return compare(a, b);
}

/** The text of NOTICES.txt. */
export function notices(packages: readonly Package[]): string {
  let list =
    "Notices for the Ferrocup extension for VS Code\n\n" +
    "Code of each project below is in this package. What ferr itself is built from is not listed\n" +
    "here: `ferr licenses` prints it.\n";
  // Where each text was first printed.
  const printed = new Map<string, string>();
  const sorted = [...packages].sort(
    (a, b) => compare(a.name, b.name) || compareVersions(a.version, b.version),
  );
  for (const { name, version, license, texts } of sorted) {
    list += `\n\n${name} ${version}\nlicense: ${license}\n\n`;
    for (const [file, content] of texts) {
      const first = printed.get(content);
      if (first === undefined) {
        list += `\n--- ${file}\n${content}`;
        printed.set(content, `${file} of ${name} ${version}`);
      } else {
        list += `\n--- ${file}: the same text as ${first} above\n`;
      }
    }
  }
  return list;
}

/**
 * The id of every module that Rolldown reads for a bundle, and of what it adds itself. It writes
 * nothing. A module of which only constants are used is not among the ones that Rolldown names in the
 * bundle, though their values are there, so every module that was read counts.
 */
export async function bundled({ output, ...input }: RolldownOptions): Promise<string[]> {
  const read: string[] = [];
  const recorder: Plugin = {
    name: "ferrocup-record-modules",
    transform(_code, id) {
      read.push(id);
    },
  };
  const bundle = await rolldown({ ...input, plugins: [recorder, input.plugins] });
  try {
    const made = await bundle.generate(output as OutputOptions);
    const named = made.output.flatMap((file) => (file.type === "chunk" ? file.moduleIds : []));
    return [...new Set([...read, ...named])];
  } finally {
    await bundle.close();
  }
}

async function main(options: readonly string[]): Promise<number> {
  const check = options[0] === "--check";
  if (options.length > (check ? 1 : 0)) {
    console.error("usage: node scripts/notices.ts [--check]");
    return 2;
  }
  const extension = path.join(import.meta.dirname, "..");
  const denyToml = readFileSync(path.join(extension, "..", "..", "deny.toml"), "utf8");
  const allowed = allowedLicenses(denyToml);
  const folders = withDependencies(
    packageFolders(await bundled(config), extension),
    path.join(extension, "node_modules", "rolldown"),
  );
  const wanted = notices(folders.map((folder) => readPackage(folder, allowed)));
  const file = path.join(extension, "NOTICES.txt");
  if (!check) {
    writeFileSync(file, wanted);
  } else if (!existsSync(file) || !readFileSync(file).equals(Buffer.from(wanted))) {
    console.error(
      "error: editors/vscode/NOTICES.txt is out of date. Run `just notices`, and read what it changes.",
    );
    return 1;
  }
  return 0;
}

if (import.meta.main) {
  process.exitCode = await main(process.argv.slice(2));
}
