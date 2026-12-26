// Checks the signature of every build of a release as the extension checks a download.
//
// `node scripts/verify.ts <version> <folder> [<public key file>]` reads the builds and their signatures
// from the folder. The keys are the ones in `src/keys.ts`, or the one in the file, for a dry run of the
// release job. Two variables say what each file must be: BUILDS holds the outputs of the jobs that
// built, as JSON, and SIGNATURES what `sha256sum` printed for the signatures and for that key.

import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import * as path from "node:path";

import { LIMITS, binaryName, signatureName } from "../src/download.ts";
import { RELEASE_KEYS } from "../src/keys.ts";
import { TARGETS, checks } from "../src/signature.ts";

export interface Release {
  readonly version: string;
  readonly folder: string;
  readonly keys: readonly string[];
  /** The hash of each file, by its name, as the job that made the file gave it. */
  readonly hashes: ReadonlyMap<string, string>;
}

/** The hashes by the names of the files. A file that no job gave a hash for has none. */
export function hashesOf(builds: string, signatures: string): Map<string, string> {
  const outputs = JSON.parse(builds) as Record<string, string | undefined>;
  const hashes = new Map<string, string>();
  for (const target of TARGETS) {
    hashes.set(binaryName(target), outputs[`sha256-${target}`] ?? "");
  }
  for (const line of signatures.split("\n")) {
    const [, hash, name] = /^([0-9a-f]{64}) {2}(\S+)$/.exec(line) ?? [];
    if (hash !== undefined && name !== undefined) {
      hashes.set(name, hash);
    }
  }
  return hashes;
}

/** Reads a file, and throws when it is not the one that its job made. */
function read(file: string, hashes: Release["hashes"]): Buffer {
  const bytes = readFileSync(file);
  const name = path.basename(file);
  if (createHash("sha256").update(bytes).digest("hex") !== hashes.get(name)) {
    throw new Error(`${name} is not the file that its job made`);
  }
  return bytes;
}

/** What is wrong with a release, one line for each target that a checker would refuse. */
export function problems({ version, folder, keys, hashes }: Release): string[] {
  return TARGETS.flatMap((target) => {
    try {
      const binary = read(path.join(folder, binaryName(target)), hashes);
      const signature = read(path.join(folder, signatureName(target)), hashes);
      if (binary.length > LIMITS.binary || signature.length > LIMITS.signature) {
        return [
          `the extension does not download as much as the build for ${target} or its signature`,
        ];
      }
      return checks(version, target, binary, signature, keys)
        ? []
        : [`${signatureName(target)} is not a signature of the build by a key that is accepted`];
    } catch (error) {
      return [String(error)];
    }
  });
}

function main([version, folder, keyFile, ...more]: readonly string[]): number {
  const { BUILDS: builds, SIGNATURES: signatures } = process.env;
  if (!version || !folder || keyFile === "" || more.length > 0 || !builds || !signatures) {
    console.error(
      "usage: node scripts/verify.ts <version> <folder> [<public key file>], with BUILDS and SIGNATURES set",
    );
    return 2;
  }
  const hashes = hashesOf(builds, signatures);
  const keys = keyFile === undefined ? RELEASE_KEYS : [read(keyFile, hashes).toString()];
  const found = problems({ version, folder, keys, hashes });
  for (const problem of found) {
    console.error(`error: ${problem}`);
  }
  return found.length === 0 ? 0 : 1;
}

if (import.meta.main) {
  process.exitCode = main(process.argv.slice(2));
}
