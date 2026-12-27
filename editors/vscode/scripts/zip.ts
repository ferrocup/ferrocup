// Reads a `.zip` file that the packaging tool made. It is no reader for a file from elsewhere.

import { inflateRawSync } from "node:zlib";

export interface Entry {
  readonly name: string;
  /** The day and the time, as the file writes them. */
  readonly day: number;
  readonly time: number;
  readonly bytes: Buffer;
}

/** The files in a `.zip` file, by its own list of them. It throws when it can't read one. */
export function* entries(zip: Buffer): Generator<Entry> {
  // The end has no comment, so it is the last 22 bytes. It says how many files there are, and where the
  // list of them starts.
  const end = zip.length - 22;
  if (end < 0 || zip.readUInt32LE(end) !== 0x06054b50) {
    throw new Error("the file does not end as a .zip file does");
  }
  let at = zip.readUInt32LE(end + 16);
  for (let left = zip.readUInt16LE(end + 10); left > 0; left -= 1) {
    const start = zip.readUInt32LE(at + 42);
    if (zip.readUInt32LE(at) !== 0x02014b50 || zip.readUInt32LE(start) !== 0x04034b50) {
      throw new Error("a file is not where the .zip file says");
    }
    const method = zip.readUInt16LE(at + 10);
    if (method !== 0 && method !== 8) {
      throw new Error(`a file is packed by method ${method}`);
    }
    const nameEnd = at + 46 + zip.readUInt16LE(at + 28);
    const from = start + 30 + zip.readUInt16LE(start + 26) + zip.readUInt16LE(start + 28);
    const packed = zip.subarray(from, from + zip.readUInt32LE(at + 20));
    yield {
      name: zip.toString("utf8", at + 46, nameEnd),
      day: zip.readUInt16LE(at + 14),
      time: zip.readUInt16LE(at + 12),
      bytes: method === 0 ? packed : inflateRawSync(packed),
    };
    at = nameEnd + zip.readUInt16LE(at + 30) + zip.readUInt16LE(at + 32);
  }
}
