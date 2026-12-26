// Release keys and signatures that a test makes for itself.

import { type KeyObject, generateKeyPairSync, sign } from "node:crypto";

export interface Pair {
  /** The public half, as `keys.ts` holds one. */
  readonly pem: string;
  readonly privateKey: KeyObject;
}

export function keyPair(namedCurve = "secp384r1"): Pair {
  const { publicKey, privateKey } = generateKeyPairSync("ec", { namedCurve });
  return { pem: publicKey.export({ type: "spki", format: "pem" }).toString(), privateKey };
}

/** The signature of a build, made here from its description and not with the code under test. */
export function signed(
  { privateKey }: Pair,
  version: string,
  target: string,
  binary: Uint8Array,
): Buffer {
  const message = Buffer.concat([Buffer.from(`ferr ${version} ${target}\n`), binary]);
  return sign("sha384", message, { key: privateKey, dsaEncoding: "der" });
}
