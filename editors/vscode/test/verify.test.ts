import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { type TestContext, test } from "node:test";

import { hashesOf, problems } from "../scripts/verify.ts";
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

test("the command gives its answer as its exit code", (t) => {
  const { folder, builds, signatures: made } = release(t);
  const key = path.join(folder, "key.pem");
  writeFileSync(key, pair.pem);
  const signatures = `${made}${sha256(Buffer.from(pair.pem))}  key.pem\n`;
  const run = (...options: string[]): number | null => {
    const script = path.join(import.meta.dirname, "..", "scripts", "verify.ts");
    const env = { ...process.env, BUILDS: JSON.stringify(builds), SIGNATURES: signatures };
    return spawnSync(process.execPath, [script, ...options], { env }).status;
  };
  assert.equal(run(version, folder, key), 0);
  // The key of this test is not one that the extension ships.
  assert.equal(run(version, folder), 1);
  assert.equal(run(version, folder, ""), 2);
  writeFileSync(key, keyPair().pem);
  assert.equal(run(version, folder, key), 1);
  assert.equal(run(version), 2);
});
