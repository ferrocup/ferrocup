// Whether the extension works with the server that a `ferr` started, from its answer to
// `initialize`. The number is of Ferrocup's own protocol: not of the editor protocol, and not the
// version of `ferr`.

/** The protocol versions that this extension works with. */
export const PROTOCOL_VERSIONS: readonly number[] = [1];

/** What a server said of itself. A member that it left out, or that has another type, is missing. */
export interface Reported {
  readonly protocolVersion?: number;
  /** The version of `ferr`, when the server says that it is one. */
  readonly ferr?: string;
}

/** Reads what a server said of itself from its answer to `initialize`, which can be anything. */
export function reported(answer: unknown): Reported {
  const protocolVersion = member(answer, "capabilities", "experimental", "protocolVersion");
  const isFerr = member(answer, "serverInfo", "name") === "ferrocup";
  const ferr = member(answer, "serverInfo", "version");
  return {
    ...(typeof protocolVersion === "number" && { protocolVersion }),
    ...(isFerr && typeof ferr === "string" && { ferr }),
  };
}

/** Whether the extension works with the server. */
export function isSupported({ protocolVersion }: Reported): boolean {
  return protocolVersion !== undefined && PROTOCOL_VERSIONS.includes(protocolVersion);
}

function member(value: unknown, ...names: string[]): unknown {
  let current = value;
  for (const name of names) {
    if (typeof current !== "object" || current === null || !Object.hasOwn(current, name)) {
      return undefined;
    }
    current = (current as Record<string, unknown>)[name];
  }
  return current;
}
