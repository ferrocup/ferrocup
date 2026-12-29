// Which build of `ferr` a machine runs. What is known of the machine is a parameter, so the tests
// cover every platform on any of them.

import type { Target } from "./signature.ts";

type GlibcTarget = Extract<Target, `${string}-linux-gnu`>;

/** The oldest glibc that the glibc builds run on: its major number, then its minor one. */
const OLDEST_GLIBC = [2, 28] as const;

/** The path of the system's loader that each glibc build names. */
export const LOADERS: Readonly<Record<GlibcTarget, string>> = {
  "aarch64-unknown-linux-gnu": "/lib/ld-linux-aarch64.so.1",
  "x86_64-unknown-linux-gnu": "/lib64/ld-linux-x86-64.so.2",
};

/** A machine, as Node describes it. */
export interface Machine {
  /** What `process.platform` gives. */
  readonly platform: string;
  /** What `process.arch` gives. */
  readonly arch: string;
  /** What {@link readReport} gives. It is asked for on Linux only. */
  readonly report: () => unknown;
}

/** The build for a machine, or `undefined` when a release has none for it. */
export function targetFor({ platform, arch, report }: Machine): Target | undefined {
  const cpu = arch === "x64" ? "x86_64" : arch === "arm64" ? "aarch64" : undefined;
  if (cpu === undefined) {
    return undefined;
  }
  switch (platform) {
    case "darwin":
      return `${cpu}-apple-darwin`;
    case "win32":
      return `${cpu}-pc-windows-msvc`;
    case "linux": {
      const glibc = `${cpu}-unknown-linux-gnu` as const;
      return runsGlibcBuild(report(), LOADERS[glibc]) ? glibc : `${cpu}-unknown-linux-musl`;
    }
    default:
      return undefined;
  }
}

/**
 * Whether a report shows a glibc that is new enough and that `ferr` would get too. An editor can run
 * on a glibc of its own, so its version counts only when the system's loader started the editor.
 * Anything else, a report that can't be read included, is a no: the musl build runs on every Linux.
 */
function runsGlibcBuild(report: unknown, loader: string): boolean {
  const { header, sharedObjects } = (report ?? {}) as {
    readonly header?: { readonly glibcVersionRuntime?: unknown } | null;
    readonly sharedObjects?: unknown;
  };
  const version = header?.glibcVersionRuntime;
  const numbers = typeof version === "string" ? /^([0-9]+)\.([0-9]+)(?![0-9])/.exec(version) : null;
  if (numbers === null) {
    return false;
  }
  const [major, minor] = [Number(numbers[1]), Number(numbers[2])];
  const [oldestMajor, oldestMinor] = OLDEST_GLIBC;
  return (
    (major > oldestMajor || (major === oldestMajor && minor >= oldestMinor)) &&
    Array.isArray(sharedObjects) &&
    sharedObjects.includes(loader)
  );
}

/** What is used of `process.report`. The types of Node leave `excludeNetwork` out. */
export interface Reporter {
  excludeNetwork?: boolean;
  getReport(): object;
}

/**
 * Node's report on this process, or `undefined` when it gives none. It holds the environment too, so
 * it goes to {@link targetFor} alone and is never kept or logged.
 */
export function readReport(reporter: Reporter | undefined): unknown {
  if (reporter === undefined) {
    return undefined;
  }
  const before = reporter.excludeNetwork;
  try {
    // Otherwise Node looks up a name for each open connection, over the network.
    reporter.excludeNetwork = true;
    return reporter.getReport();
  } catch {
    return undefined;
  } finally {
    if (before !== undefined) {
      reporter.excludeNetwork = before;
    }
  }
}

/** The build that a session uses. It is worked out once, so that every step uses the same one. */
export class SessionTarget {
  #current: Target | undefined;
  /** Whether a glibc build of any version is known to have run, so that the system can load them. */
  #isProven = false;

  constructor(machine: Machine) {
    this.#current = targetFor(machine);
  }

  /** The build to use now, or `undefined` when a release has none for this machine. */
  get current(): Target | undefined {
    return this.#current;
  }

  /**
   * Whether the system may be unable to load the build for `target`: a glibc build, while none of any
   * version is known to have run.
   */
  isInDoubt(target: Target): boolean {
    return isGlibc(target) && !this.#isProven;
  }

  /**
   * Called when a build for `target` opened a session or ran a command. When that is a glibc build, one that did not
   * start before it had another reason, so the session goes back to the glibc builds.
   */
  opened(target: Target): void {
    if (isGlibc(target)) {
      this.#isProven = true;
      this.#current = target;
    }
  }

  /**
   * Turns to the musl build for the rest of the session, once the glibc build of `target` did not
   * start. Gives whether there is now another build to use than `target`. When a glibc build of any
   * version is known to have run, the system is not why this one did not.
   */
  didNotStart(target: Target): boolean {
    if (target === this.#current && this.isInDoubt(target)) {
      this.#current =
        target === "x86_64-unknown-linux-gnu"
          ? "x86_64-unknown-linux-musl"
          : "aarch64-unknown-linux-musl";
    }
    return target !== this.#current;
  }
}

function isGlibc(target: Target): target is GlibcTarget {
  return target in LOADERS;
}
