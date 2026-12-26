// The check that a build of `ferr` is one that Ferrocup released: a detached ECDSA signature on
// P-384 with SHA-384, in DER, over the line `ferr <version> <target>`, a line feed and the binary.

import { createPublicKey, verify } from "node:crypto";

/** The targets that a release has a build for, by Rust's names, as the signing tool lists them. */
export const TARGETS = [
  "aarch64-apple-darwin",
  "aarch64-pc-windows-msvc",
  "aarch64-unknown-linux-gnu",
  "aarch64-unknown-linux-musl",
  "x86_64-apple-darwin",
  "x86_64-pc-windows-msvc",
  "x86_64-unknown-linux-gnu",
  "x86_64-unknown-linux-musl",
] as const;

export type Target = (typeof TARGETS)[number];

/**
 * Whether `text` is a version of a release: three numbers without a leading zero, as the
 * signing tool takes it.
 */
export function isVersion(text: string): boolean {
  return /^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$/.test(text);
}

/**
 * Whether `signature` is one of `keys`' signature of `binary` as the build of `version` for
 * `target`, which are the ones that were asked for and never ones that came with the binary.
 *
 * It never throws. A key that can't be read or is not on P-384 is passed over, and a signature that
 * is not DER does not check. Nor does an empty binary, which the signing tool never signs.
 */
export function checks(
  version: string,
  target: Target,
  binary: Uint8Array,
  signature: Uint8Array,
  keys: readonly string[],
): boolean {
  if (!isVersion(version) || !TARGETS.includes(target) || binary.length === 0) {
    return false;
  }
  // Both are ASCII, as the line above holds them to.
  const message = Buffer.concat([Buffer.from(`ferr ${version} ${target}\n`, "latin1"), binary]);
  return keys.some((pem) => isSignedBy(pem, message, signature));
}

function isSignedBy(pem: string, message: Uint8Array, signature: Uint8Array): boolean {
  // Node would also take a private key here, and use its public half. A package that carries one by
  // mistake must not seem to work.
  if (!pem.startsWith("-----BEGIN PUBLIC KEY-----")) {
    return false;
  }
  try {
    const key = createPublicKey({ key: pem, format: "pem" });
    return (
      key.asymmetricKeyType === "ec" &&
      key.asymmetricKeyDetails?.namedCurve === "secp384r1" &&
      verify("sha384", message, { key, dsaEncoding: "der" }, signature)
    );
  } catch {
    return false;
  }
}
