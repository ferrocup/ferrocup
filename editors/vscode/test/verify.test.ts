import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { type TestContext, test } from "node:test";

import { rolldown } from "rolldown";

import manifest from "../package.json" with { type: "json" };
import { makePackage } from "../scripts/package.ts";
import { hashesOf, keysIn, main, problems } from "../scripts/verify.ts";
import { LIMITS, binaryName, signatureName } from "../src/download.ts";
import { TARGETS } from "../src/signature.ts";
import { keyPair, signed } from "./release.ts";

const version = "1.2.0";
const pair = keyPair();
const [target] = TARGETS;

const sha256 = (bytes: Uint8Array): string => createHash("sha256").update(bytes).digest("hex");

/** The files of a release in a folder of the test's own, and what the jobs said of them. */
function release(t: TestContext) {
  const folder = mkdtempSync(path.join(tmpdir(), "ferrocup-verify-"));
  t.after(() => rmSync(folder, { recursive: true }));
  const builds: Record<string, string> = {};
  let signatures = "";
  for (const made of TARGETS) {
    const binary = Buffer.from(`the build for ${made}`);
    const signature = signed(pair, version, made, binary);
    writeFileSync(path.join(folder, binaryName(made)), binary);
    writeFileSync(path.join(folder, signatureName(made)), signature);
    builds[`sha256-${made}`] = sha256(binary);
    builds[`notices-${made}`] = sha256(Buffer.from("other"));
    signatures += `${sha256(signature)}  ${signatureName(made)}\n`;
  }
  const check = (more: Partial<Parameters<typeof problems>[0]> = {}): string[] => {
    const hashes = hashesOf(JSON.stringify(builds), signatures);
    return problems({ version, folder, keys: [pair.pem], hashes, ...more });
  };
  return { folder, builds, signatures, check };
}

test("a release passes when each build has its signature", (t) => {
  assert.deepEqual(release(t).check(), []);
});

test("every build is refused for another key, no key or another version", (t) => {
  const { check } = release(t);
  for (const more of [{ keys: [keyPair().pem] }, { keys: [] }, { version: "1.2.1" }]) {
    const found = check(more);
    assert.equal(found.length, TARGETS.length);
    assert.match(found.join("\n"), /not a signature of the build/);
  }
});

test("a file that its job did not make is refused", (t) => {
  const { folder, builds, signatures, check } = release(t);
  for (const name of [binaryName(target), signatureName(target)]) {
    const file = path.join(folder, name);
    const bytes = readFileSync(file);
    writeFileSync(file, Buffer.concat([bytes, bytes]));
    assert.match(check().join("\n"), /^Error: ferr-\S+ is not the file that its job made$/);
    rmSync(file);
    assert.match(check().join("\n"), /^Error: ENOENT/);
    writeFileSync(file, bytes);
  }
  for (const hashes of [hashesOf("{}", signatures), hashesOf(JSON.stringify(builds), "")]) {
    assert.equal(check({ hashes }).length, TARGETS.length);
  }
});

test("a file that the extension would not download whole is refused", (t) => {
  const { folder, check } = release(t);
  const long = Buffer.alloc(LIMITS.signature + 1);
  writeFileSync(path.join(folder, signatureName(target)), long);
  const hashes = new Map([[signatureName(target), sha256(long)]]);
  const binary = readFileSync(path.join(folder, binaryName(target)));
  hashes.set(binaryName(target), sha256(binary));
  assert.match(check({ hashes })[0] ?? "", /does not download as much/);
});

/** The code of the extension with these keys, as the bundler writes it. */
async function bundled(t: TestContext, keys: readonly string[]): Promise<string> {
  const folder = mkdtempSync(path.join(tmpdir(), "ferrocup-verify-"));
  t.after(() => rmSync(folder, { recursive: true }));
  const input = path.join(folder, "keys.ts");
  const list = keys.map((key) => `\`${key}\``).join(", ");
  const check = 'keys.every((key) => key.startsWith("-----BEGIN PUBLIC KEY-----"))';
  writeFileSync(input, `const keys: string[] = [${list}];\nconsole.log(keys, ${check});\n`);
  const bundle = await rolldown({ input });
  const { output } = await bundle.generate({ format: "cjs" });
  await bundle.close();
  return output[0].code;
}

test("the keys are the ones in the code of the extension", async (t) => {
  const keys = [pair.pem, keyPair().pem];
  assert.deepEqual(keysIn(await bundled(t, keys)), keys);
  assert.deepEqual(keysIn(await bundled(t, [])), []);
  assert.deepEqual(keysIn(JSON.stringify(keys)), keys);
});

test("the command takes a release that the extension would take, and no other", async (t) => {
  const { folder, builds, signatures } = release(t);
  const key = path.join(folder, "key.pem");
  writeFileSync(key, pair.pem);
  const name = `ferrocup-${version}.vsix`;
  let sums = "";
  /** Makes the extension's package with these keys. */
  const pack = async (keys: readonly string[]): Promise<void> => {
    const root = mkdtempSync(path.join(tmpdir(), "ferrocup-verify-"));
    t.after(() => rmSync(root, { recursive: true }));
    const extension = path.join(root, "editors", "vscode");
    mkdirSync(path.join(extension, "dist"), { recursive: true });
    writeFileSync(path.join(extension, "dist", "extension.cjs"), await bundled(t, keys));
    writeFileSync(path.join(extension, "package.json"), JSON.stringify({ ...manifest, version }));
    for (const file of ["LICENSE-MIT", "LICENSE-APACHE"]) {
      writeFileSync(path.join(root, file), file);
    }
    for (const file of ["README.md", "NOTICES.txt"]) {
      writeFileSync(path.join(extension, file), file);
    }
    await makePackage(root, 1_798_202_096, folder);
    const hash = sha256(readFileSync(path.join(folder, name)));
    sums = `${hash}  ${name}\n${signatures}${sha256(Buffer.from(pair.pem))}  key.pem\n`;
  };
  const variables = () => ({ BUILDS: JSON.stringify(builds), SUMS: sums });
  const run = (shipped: readonly string[], ...options: string[]): number =>
    main([version, folder, ...options], variables(), shipped);

  // A dry run may come before the extension has keys.
  await pack([]);
  assert.equal(run([], key), 0);
  assert.equal(run([]), 1);
  const keys = [keyPair().pem, pair.pem];
  await pack(keys);
  assert.equal(run(keys), 0);
  assert.equal(run(keys, key), 0);
  // The package has other keys than the source, in a dry run too.
  for (const other of [[], [pair.pem], [pair.pem, keyPair().pem], keys.toReversed()]) {
    assert.equal(run(other), 1);
    assert.equal(run(other, key), 1);
  }
  // The keys agree, and none is the one that signed.
  const unknown = [keyPair().pem];
  await pack(unknown);
  assert.equal(run(unknown), 1);
  // The extension takes no key that starts with a line feed, so no such release may pass.
  const unusable = [`\n${pair.pem}`];
  await pack(unusable);
  assert.equal(run(unusable), 1);
  // Another package than the one that its job made.
  await pack(keys);
  sums = sums.replace(/^.{64}/, "0".repeat(64));
  assert.equal(run(keys), 1);
  assert.equal(run(keys, key), 1);
  await pack([]);
  writeFileSync(key, keyPair().pem);
  assert.throws(() => run([], key), /key\.pem is not the file that its job made/);
  assert.equal(run([], ""), 2);
  assert.equal(main([version], variables(), []), 2);
});

test("the command ends with that exit code", () => {
  const script = path.join(import.meta.dirname, "..", "scripts", "verify.ts");
  assert.equal(spawnSync(process.execPath, [script, version]).status, 2);
});
