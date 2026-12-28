// The code and the configuration in the fragment of a link. Once the site is published, links stand in
// issues for years, so each form that was ever published is still read. The design document is
// `docs/design/playground.md`, "A link can hold the code and the configuration".

import type { Texts } from "./answer.ts";

/** The most characters of a link that is made. */
export const LONGEST_LINK = 32_000;
/** The most bytes that the data of a link may expand to. */
export const MOST_BYTES = 1024 * 1024;

/** The number of the form that is written, and what follows it. */
const FIRST_FORM = "1.";

/** The fragment that holds the texts, without its `#`. */
export async function toFragment({ java, configuration }: Texts): Promise<string> {
  const json = new TextEncoder().encode(JSON.stringify({ java, configuration }));
  const packed = await new Response(
    new Blob([json]).stream().pipeThrough(new CompressionStream("deflate-raw")),
  ).bytes();
  return FIRST_FORM + toBase64Url(packed);
}

/** The texts that a fragment holds, or `undefined` when it holds none that can be read. */
export async function fromFragment(fragment: string): Promise<Texts | undefined> {
  if (!fragment.startsWith(FIRST_FORM)) {
    return undefined;
  }
  try {
    const packed = fromBase64Url(fragment.slice(FIRST_FORM.length));
    const json = new TextDecoder("utf-8", { fatal: true }).decode(await expand(packed));
    const value: unknown = JSON.parse(json);
    if (typeof value !== "object" || value === null) {
      return undefined;
    }
    const { java, configuration } = value as Readonly<Record<string, unknown>>;
    return typeof java === "string" && typeof configuration === "string"
      ? { java, configuration }
      : undefined;
  } catch {
    // It is no Base64, no DEFLATE, no UTF-8 or no JSON, or it is too large.
    return undefined;
  }
}

/** Expands the data, and stops with an error once it is too large. */
async function expand(packed: Uint8Array<ArrayBuffer>): Promise<Uint8Array> {
  const reader = new Blob([packed])
    .stream()
    .pipeThrough(new DecompressionStream("deflate-raw"))
    .getReader();
  const parts: Uint8Array[] = [];
  let length = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) {
      break;
    }
    length += value.length;
    if (length > MOST_BYTES) {
      await reader.cancel();
      throw new Error("the data is too large");
    }
    parts.push(value);
  }
  const all = new Uint8Array(length);
  let at = 0;
  for (const part of parts) {
    all.set(part, at);
    at += part.length;
  }
  return all;
}

function toBase64Url(bytes: Uint8Array): string {
  const binary = Array.from(bytes, (byte) => String.fromCharCode(byte)).join("");
  return btoa(binary).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
}

function fromBase64Url(text: string): Uint8Array<ArrayBuffer> {
  if (!/^[A-Za-z0-9_-]+$/.test(text)) {
    throw new Error("the data is not in Base64");
  }
  const binary = atob(text.replaceAll("-", "+").replaceAll("_", "/"));
  return Uint8Array.from(binary, (character) => character.charCodeAt(0));
}
