// The number of workers in a person's own settings.

import type { Inspected } from "./binary.ts";

/** The number to send to the server, if any, or the value that is no such number. */
export type Workers =
  | { readonly kind: "workers"; readonly count?: number }
  | { readonly kind: "notWhole"; readonly value: string };

/** Reads only a person's own value, as is done for the path, so that a repository can't choose it. */
export function ownWorkers(inspected: Inspected | undefined): Workers {
  const value = inspected?.globalValue;
  if (value === undefined || value === null) {
    return { kind: "workers" };
  }
  return typeof value === "number" && Number.isInteger(value) && value >= 0
    ? { kind: "workers", count: value }
    : { kind: "notWhole", value: JSON.stringify(value) };
}
