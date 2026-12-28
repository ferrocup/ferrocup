import assert from "node:assert/strict";
import { createPublicKey, generateKeyPairSync, sign } from "node:crypto";
import { readFileSync } from "node:fs";
import * as path from "node:path";
import { test } from "node:test";

import { RELEASE_KEYS } from "../src/keys.ts";
import { TARGETS, type Target, checks, isVersion } from "../src/signature.ts";
import { keyPair, signed } from "./release.ts";

const pair = keyPair();
const other = keyPair();
const version = "1.2.0";
const target = "aarch64-apple-darwin";
const binary = Buffer.from([0x7f, 0, 0xff, 0x0a, 0x0d]);
const signature = signed(pair, version, target, binary);

/** What the signing tool wrote with the example key that RFC 6979 publishes. */
const vectors = JSON.parse(
  readFileSync(
    path.join(import.meta.dirname, "..", "..", "..", "tools", "stable", "sign", "vectors.json"),
    "utf8",
  ),
) as {
  readonly publicKey: string;
  readonly cases: readonly {
    readonly version: string;
    readonly target: Target;
    readonly binary: string;
    readonly signature: string;
  }[];
};

test("a good signature checks under either of the two keys, and under no other", () => {
  assert.equal(checks(version, target, binary, signature, [pair.pem, other.pem]), true);
  assert.equal(checks(version, target, binary, signature, [other.pem, pair.pem]), true);
  assert.equal(checks(version, target, binary, signature, [other.pem]), false);
  assert.equal(checks(version, target, binary, signature, []), false);
});

test("a signature is for one binary, one version and one target", () => {
  const keys = [pair.pem];
  for (let index = 0; index < binary.length; index += 1) {
    const changed = Buffer.from(binary);
    changed[index]! ^= 1;
    assert.equal(checks(version, target, changed, signature, keys), false, `byte ${index}`);
  }
  assert.equal(checks(version, target, binary.subarray(1), signature, keys), false);
  assert.equal(checks(version, target, Buffer.alloc(0), signature, keys), false);
  assert.equal(checks("1.2.1", target, binary, signature, keys), false);
  for (const another of TARGETS.filter((name) => name !== target)) {
    assert.equal(checks(version, another, binary, signature, keys), false, another);
  }
});

test("bytes that are not a signature in DER do not check, and nothing throws", () => {
  const raw = sign("sha384", Buffer.concat([Buffer.from(`ferr ${version} ${target}\n`), binary]), {
    key: pair.privateKey,
    dsaEncoding: "ieee-p1363",
  });
  for (const bytes of [
    raw,
    Buffer.alloc(0),
    Buffer.from("not a signature"),
    Buffer.alloc(300, 0x30),
    signature.subarray(0, -1),
    Buffer.concat([signature, Buffer.from([0])]),
    // Zero for both numbers.
    Buffer.from("3006020100020100", "hex"),
  ]) {
    assert.equal(checks(version, target, binary, bytes, [pair.pem]), false, bytes.toString("hex"));
  }
});

test("a key of another kind is passed over, even when it made the signature", () => {
  const rsa = generateKeyPairSync("rsa", { modulusLength: 2048 });
  const others = [
    keyPair("prime256v1"),
    keyPair("secp521r1"),
    {
      pem: rsa.publicKey.export({ type: "spki", format: "pem" }).toString(),
      privateKey: rsa.privateKey,
    },
  ];
  for (const made of others) {
    const own = signed(made, version, target, binary);
    assert.equal(checks(version, target, binary, own, [made.pem]), false);
    assert.equal(checks(version, target, binary, signature, [made.pem, pair.pem]), true);
  }
});

test("a key that cannot be read is passed over", () => {
  const cut = pair.pem.slice(0, 100);
  // A private key is one that must never be here.
  const secret = pair.privateKey.export({ type: "pkcs8", format: "pem" }).toString();
  for (const bad of ["", "not a key", cut, secret]) {
    assert.equal(checks(version, target, binary, signature, [bad]), false);
    assert.equal(checks(version, target, binary, signature, [bad, pair.pem]), true);
  }
});

test("a version is three numbers and nothing else", () => {
  for (const good of ["0.0.0", "1.2.0", "10.20.30"]) {
    assert.equal(isVersion(good), true, good);
  }
  const bad = [
    "",
    "1.2",
    "1.2.3.4",
    "v1.2.0",
    "01.2.0",
    "1.02.0",
    "1.2.00",
    "1.2.0-rc.1",
    "1.2.0+a",
  ];
  bad.push("1.2.0\n", "\n1.2.0", " 1.2.0", "1..0", "../1.2.0", "1.2.0/..", "+1.2.0", "1.2.\u0663");
  for (const text of bad) {
    assert.equal(isVersion(text), false, JSON.stringify(text));
    // A signature of the line that such a version would make does not help.
    const own = signed(pair, text, target, binary);
    assert.equal(checks(text, target, binary, own, [pair.pem]), false, JSON.stringify(text));
  }
});

test("an empty binary does not check, even with its own signature", () => {
  const nothing = Buffer.alloc(0);
  const own = signed(pair, version, target, nothing);
  assert.equal(checks(version, target, nothing, own, [pair.pem]), false);
});

test("a target that no release has does not check", () => {
  const made = "x86_64-unknown-freebsd";
  const own = signed(pair, version, made, binary);
  assert.equal(checks(version, made as Target, binary, own, [pair.pem]), false);
});

test("what the signing tool signs checks, for every target", () => {
  for (const made of vectors.cases) {
    const bytes = Buffer.from(made.binary, "hex");
    const given = Buffer.from(made.signature, "hex");
    for (const keys of [
      [vectors.publicKey, other.pem],
      [other.pem, vectors.publicKey],
    ]) {
      assert.equal(checks(made.version, made.target, bytes, given, keys), true, made.target);
    }
  }
});

test("the targets are the signing tool's", () => {
  assert.deepEqual(
    vectors.cases.map((made) => made.target),
    [...TARGETS],
  );
});

test("there are two release keys, and they differ", () => {
  assert.equal(RELEASE_KEYS.length, 2);
  assert.equal(new Set(RELEASE_KEYS).size, 2);
});

test("a release key is a whole public key on P-384", () => {
  // A damaged one would be passed over in silence, and may be the one that is not in use yet.
  const isWhole = (pem: string): boolean => {
    // Node takes one with something before it, and the extension does not.
    if (!pem.startsWith("-----BEGIN PUBLIC KEY-----\n")) {
      return false;
    }
    try {
      const key = createPublicKey(pem);
      return key.asymmetricKeyDetails?.namedCurve === "secp384r1";
    } catch {
      return false;
    }
  };
  assert.equal(isWhole(pair.pem), true);
  assert.equal(isWhole(`\n${pair.pem}`), false);
  const at = pair.pem.length - 60;
  const damaged =
    pair.pem.slice(0, at) + (pair.pem[at] === "A" ? "B" : "A") + pair.pem.slice(at + 1);
  assert.equal(isWhole(damaged), false);
  for (const key of RELEASE_KEYS) {
    assert.equal(isWhole(key), true, key);
  }
});
