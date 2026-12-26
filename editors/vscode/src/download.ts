// The download of a build of `ferr` and its signature, and the check of both. Everything stays in
// memory: nothing is written, so a download that fails leaves nothing behind.
//
// The requests use Node's `http` and `https`, which follow the editor's proxy settings.

import * as http from "node:http";
import * as https from "node:https";

import { type Target, checks, isVersion } from "./signature.ts";

/** Where builds come from. `address.ts` holds the one that ships, and a test passes its own. */
export interface Source {
  readonly releases: string;
  readonly isAllowed: (address: URL) => boolean;
}

export interface Limits {
  /** The most bytes of a binary. */
  readonly binary: number;
  /** The most bytes of a signature. In DER, one on P-384 has at most 104. */
  readonly signature: number;
  /** The most milliseconds that a request goes without a byte. */
  readonly idle: number;
  /** The most milliseconds for both files together. */
  readonly total: number;
}

export const LIMITS: Limits = {
  binary: 256 * 1024 * 1024,
  signature: 256,
  idle: 30_000,
  total: 10 * 60_000,
};

const MOST_REDIRECTS = 5;

export interface Request {
  readonly version: string;
  readonly target: Target;
  readonly keys: readonly string[];
  readonly source: Source;
  readonly limits?: Limits;
}

/** A build whose signature checks, with that signature. */
export interface Build {
  readonly binary: Buffer;
  readonly signature: Buffer;
}

export type Download =
  | ({ readonly kind: "downloaded" } & Build)
  /** The extension carries no key, so no build could pass the check, and nothing was asked for. */
  | { readonly kind: "noKeys" }
  /** Both files came, and they are not the release that was asked for. */
  | { readonly kind: "notARelease" }
  /** A file did not come. `reason` can be shown: it holds no address's query. */
  | { readonly kind: "failed"; readonly reason: string };

/** The name of a target's binary among a release's files. */
export function binaryName(target: Target): string {
  return `ferr-${target}${target.endsWith("-windows-msvc") ? ".exe" : ""}`;
}

/** The name of the signature of that binary. */
export function signatureName(target: Target): string {
  return `ferr-${target}.sig`;
}

/** Downloads one build and checks it. It never throws. */
export async function download(request: Request): Promise<Download> {
  const { version, target, keys, source, limits = LIMITS } = request;
  if (keys.length === 0) {
    return { kind: "noKeys" };
  }
  if (!isVersion(version)) {
    return { kind: "failed", reason: "the version is not three numbers" };
  }
  const folder = `${source.releases}/v${version}`;
  // Ends both requests: when one fails, or when the time for both is over.
  const stop = new AbortController();
  const late = setTimeout(() => {
    stop.abort(new Error(`it took longer than ${duration(limits.total)}`));
  }, limits.total);
  try {
    const get = (name: string, limit: number): Promise<Buffer> =>
      follow(`${folder}/${name}`, limit, limits.idle, source.isAllowed, stop.signal);
    const [binary, signature] = await Promise.all([
      get(binaryName(target), limits.binary),
      get(signatureName(target), limits.signature),
    ]);
    return checks(version, target, binary, signature, keys)
      ? { kind: "downloaded", binary, signature }
      : { kind: "notARelease" };
  } catch (error) {
    stop.abort(error);
    return { kind: "failed", reason: error instanceof Error ? error.message : String(error) };
  } finally {
    clearTimeout(late);
  }
}

/** The file at an address, or at the one that its redirects lead to. */
async function follow(
  first: string,
  limit: number,
  idle: number,
  isAllowed: (address: URL) => boolean,
  signal: AbortSignal,
): Promise<Buffer> {
  let address = new URL(first);
  for (let redirects = 0; ; redirects += 1) {
    // Node would send these as a credential.
    address.username = "";
    address.password = "";
    if (!isAllowed(address)) {
      throw new Error(`${shown(address)} is not an address that a download may use`);
    }
    const answer = await ask(address, limit, idle, signal);
    if (Buffer.isBuffer(answer)) {
      return answer;
    }
    if (redirects === MOST_REDIRECTS) {
      throw new Error(`there were more than ${MOST_REDIRECTS} redirects`);
    }
    if (!URL.canParse(answer.location, address.href)) {
      throw new Error(`${shown(address)} redirects to something that is not an address`);
    }
    address = new URL(answer.location, address);
  }
}

/** One request: the file that it answers with, or where it redirects to. */
function ask(
  address: URL,
  limit: number,
  idle: number,
  signal: AbortSignal,
): Promise<Buffer | { readonly location: string }> {
  const { promise, resolve, reject } = Promise.withResolvers<
    Buffer | { readonly location: string }
  >();
  const from = shown(address);
  const client = address.protocol === "https:" ? https : http;
  const headers = {
    accept: "application/octet-stream",
    "user-agent": "ferrocup-vscode",
    // Node would otherwise hold the connection open after the file, for a next request.
    connection: "close",
  };
  const request = client.get(address, { headers });

  // Each way to an end goes through here, so that no connection and no timer is left.
  const end = (settle: () => void): void => {
    clearTimeout(silence);
    signal.removeEventListener("abort", stopped);
    settle();
    request.destroy();
  };
  const fail = (reason: string): void => end(() => reject(new Error(`${from} ${reason}`)));
  const stopped = (): void => end(() => reject(signal.reason));
  // This one runs from before there is a connection, unlike the timeout of a request.
  const silence = setTimeout(() => fail(`sent nothing for ${duration(idle)}`), idle);
  signal.addEventListener("abort", stopped);
  if (signal.aborted) {
    stopped();
  }

  request.on("error", (error) => fail(`cannot be read: ${error.message}`));
  let hasAnswer = false;
  request.on("close", () => {
    if (!hasAnswer) {
      fail("closed the connection without an answer");
    }
  });
  request.on("response", (response) => {
    hasAnswer = true;
    silence.refresh();
    const { statusCode: status = 0, headers: answered } = response;
    if ([301, 302, 303, 307, 308].includes(status) && answered.location !== undefined) {
      const { location } = answered;
      end(() => resolve({ location }));
      return;
    }
    if (status !== 200) {
      fail(`answered with ${status}`);
      return;
    }
    if (Number(answered["content-length"] ?? 0) > limit) {
      fail(`is larger than ${limit} bytes`);
      return;
    }
    // The bytes go into one buffer, which grows up to the limit. To keep the parts themselves would
    // cost far more than their bytes when a server sends many small ones.
    let file = Buffer.alloc(Math.min(limit, 64 * 1024));
    let size = 0;
    response.on("data", (part: Buffer) => {
      silence.refresh();
      const next = size + part.length;
      if (next > limit) {
        fail(`is larger than ${limit} bytes`);
        return;
      }
      if (next > file.length) {
        const larger = Buffer.alloc(Math.min(limit, Math.max(next, 2 * file.length)));
        file.copy(larger, 0, 0, size);
        file = larger;
      }
      part.copy(file, size);
      size = next;
    });
    response.on("error", (error) => fail(`was cut short: ${error.message}`));
    // Only a whole answer has an `end`. Node gives an error for one that was cut short.
    response.on("end", () => end(() => resolve(file.subarray(0, size))));
  });
  return promise;
}

/** An address as a message shows it, without its query, which can hold a key to a file. */
function shown({ protocol, host, pathname }: URL): string {
  return `${protocol}//${host}${pathname}`;
}

function duration(milliseconds: number): string {
  return `${milliseconds / 1000} seconds`;
}
