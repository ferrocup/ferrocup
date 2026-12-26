// Where Ferrocup keeps its files on a person's machine. Every client tool of Ferrocup shares the
// place, so it is a public contract. No setting and no variable of Ferrocup's own moves it.

import * as path from "node:path";

import { isAbsolute } from "./binary.ts";

/** What the place depends on. */
export interface Person {
  readonly platform: NodeJS.Platform;
  readonly env: Readonly<Record<string, string | undefined>>;
  /** The person's home folder. */
  readonly home: string;
}

/**
 * The cache directory, in the folder that each system has for a person's caches, or `undefined` when
 * the system names no absolute path for that one.
 */
export function cacheDirectory({ platform, env, home }: Person): string | undefined {
  switch (platform) {
    case "win32": {
      const local = env["LOCALAPPDATA"] ?? "";
      return isAbsolute(local, platform) ? path.win32.join(local, "ferrocup") : undefined;
    }
    case "darwin":
      return home.startsWith("/") ? path.posix.join(home, "Library/Caches/ferrocup") : undefined;
    default: {
      // The XDG Base Directory Specification: an empty value counts as not set, and one that is not
      // an absolute path is passed over.
      const caches = env["XDG_CACHE_HOME"] ?? "";
      if (caches.startsWith("/")) {
        return path.posix.join(caches, "ferrocup");
      }
      return home.startsWith("/") ? path.posix.join(home, ".cache/ferrocup") : undefined;
    }
  }
}
