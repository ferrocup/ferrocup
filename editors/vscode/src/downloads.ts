// When a build is downloaded: once a server or a command needs one that is not installed, and a person
// allows it.

import type { Inspected } from "./binary.ts";
import { type Failure, versionCause } from "./failures.ts";
import type { Obtained } from "./install.ts";
import {
  copyMessage,
  declinedMessage,
  neverMessage,
  notDownloadedMessage,
  offerText,
} from "./messages.ts";
import type { Target } from "./signature.ts";

/** What a person can answer to the offer. One who closes it gives no answer. */
export const ANSWERS = ["Download", "Always Download", "Not Now"] as const;
export type Answer = (typeof ANSWERS)[number];

/** The values of the setting. */
export type Asking = "ask" | "always" | "never";

/**
 * What a person's own settings say. As for the path, nothing else is read, so that a repository can't
 * choose it. A value that is none of the three counts as `ask`, which downloads nothing by itself.
 */
export function ownAsking(inspected: Inspected | undefined): Asking {
  const value = inspected?.globalValue;
  return value === "always" || value === "never" ? value : "ask";
}

export interface DownloadsOptions {
  /** What the settings say now, or `undefined` while a path is set: nothing is downloaded then. */
  readonly asking: () => Asking | undefined;
  /** Whether open files wait for the build now. */
  readonly isNeeded: (version: string, target: Target) => boolean;
  /** Shows the offer. */
  readonly offer: (text: string) => PromiseLike<Answer | undefined>;
  /** Sets the setting to `always`. */
  readonly setAlways: () => PromiseLike<void>;
  /** Downloads, checks and installs a build, and shows meanwhile that it does. */
  readonly obtain: (version: string, target: Target) => Promise<Obtained>;
  readonly tell: (failure: Failure) => void;
  readonly info: (text: string) => void;
  readonly error: (text: string) => void;
}

/** An offer that has no answer yet. */
interface Offer {
  /** Shows it once more, for a person who does not see it any more. */
  readonly show: () => void;
  /** Ends it, so that the settings are read again. */
  readonly drop: () => void;
}

/**
 * Whether a build was installed, or `notNeeded` when no file waits for it any more. That is no failure
 * and no answer, so the next file that needs the build has it offered again.
 */
export type Met = boolean | "notNeeded";

export class Downloads {
  readonly #options: DownloadsOptions;
  /** The needs that are not met yet, by build. */
  readonly #needs = new Map<string, Promise<Met>>();
  readonly #offers = new Map<string, Offer>();
  /** The builds whose offer was turned down. */
  readonly #declined = new Set<string>();
  /** The builds that were downloaded before, whatever came of it. None is again without an answer. */
  readonly #tried = new Set<string>();
  /** The builds that were installed in this session. */
  readonly #installed = new Set<string>();
  /** What the setting said last, whether or not a path is set. */
  #asking: Asking | undefined;

  constructor(options: DownloadsOptions) {
    this.#options = options;
    this.#asking = options.asking();
  }

  /**
   * Gets a build that is not installed, when that is allowed. Gives whether it was installed, so that
   * a start can be tried again, which checks the copy. A second need for a build joins the first.
   */
  need(version: string, target: Target): Promise<Met> {
    const key = `${version} ${target}`;
    let need = this.#needs.get(key);
    if (need === undefined) {
      need = this.#get(version, target, key).finally(() => this.#needs.delete(key));
      this.#needs.set(key, need);
    } else {
      this.#offers.get(key)?.show();
    }
    return need;
  }

  /** Called when one of the settings changed. */
  changed(): void {
    const asking = this.#options.asking();
    if (asking === "always" && this.#asking !== "always") {
      // A person who chose that now has answered every offer.
      this.#declined.clear();
      this.#tried.clear();
    }
    this.#asking = asking ?? this.#asking;
    for (const { drop } of this.#offers.values()) {
      drop();
    }
  }

  async #get(version: string, target: Target, key: string): Promise<Met> {
    const { asking, obtain, tell, info } = this.#options;
    const allowed = await this.#isAllowed(version, target, key);
    if (allowed !== true) {
      return allowed;
    }
    this.#tried.add(key);
    info(`Downloading version ${version} for ${target}`);
    const obtained = await obtain(version, target);
    if (obtained.kind === "installed") {
      this.#installed.add(key);
      info(`Version ${version} for ${target} is in "${obtained.folder}"`);
      return true;
    }
    info(`Version ${version} for ${target} was not installed: ${obtained.kind}`);
    // Once a path is set, it is no concern any more.
    if (asking() !== undefined) {
      tell(
        obtained.kind === "noKeys"
          ? { cause: obtained.kind, message: copyMessage(obtained, version) }
          : {
              cause: `${versionCause(version)}${obtained.kind}`,
              message: notDownloadedMessage(obtained, version),
            },
      );
    }
    return false;
  }

  /** Whether the settings, or a person's answer, allow the download. */
  async #isAllowed(version: string, target: Target, key: string): Promise<Met> {
    const { asking: ask, isNeeded, tell, info } = this.#options;
    const cause = `${versionCause(version)}notInstalled`;
    const notNeeded = (): Met => {
      info(`Version ${version} for ${target} is not needed any more, so it is not downloaded`);
      return "notNeeded";
    };
    let isAnswered = false;
    for (;;) {
      // It is read again after each wait: an offer may be answered hours later.
      const asking = ask();
      if (asking === undefined) {
        return false;
      }
      // A change of the setting tries each version again, and its last file may be closed by now.
      if (!isAnswered && !isNeeded(version, target)) {
        return notNeeded();
      }
      if (asking === "never") {
        tell({ cause, message: neverMessage(version) });
        return false;
      }
      if (isAnswered || (asking === "always" && !this.#tried.has(key))) {
        return true;
      }
      if (this.#declined.has(key)) {
        tell({ cause, message: declinedMessage(version, asking) });
        return false;
      }
      const answer = await this.#offer(version, key);
      // Asked before the setting changes, because each version that failed is started again then.
      const isStillNeeded = isNeeded(version, target);
      if (answer !== "dropped" && answer !== "Download" && answer !== "Always Download") {
        this.#declined.add(key);
        info(`The download of version ${version} was turned down`);
        return false;
      }
      isAnswered = answer !== "dropped";
      // Neither value that forbids a download is ever overwritten.
      if (answer === "Always Download" && ask() === "ask") {
        await this.#setAlways();
      }
      if (!isStillNeeded) {
        return notNeeded();
      }
    }
  }

  async #offer(version: string, key: string): Promise<Answer | "dropped" | undefined> {
    const { offer, info } = this.#options;
    const { promise, resolve, reject } = Promise.withResolvers<Answer | "dropped" | undefined>();
    // On Linux the first build may not run there.
    const isOther = [...this.#installed].some(
      (other) => other !== key && other.startsWith(`${version} `),
    );
    let newest = 0;
    const show = (): void => {
      info(`Version ${version} is not installed, and its download is offered`);
      newest += 1;
      const own = newest;
      offer(offerText(version, isOther)).then((answer) => {
        // VS Code closes a notification when the same one is shown again, which is no answer.
        if (answer !== undefined || own === newest) {
          resolve(answer);
        }
      }, reject);
    };
    this.#offers.set(key, { show, drop: () => resolve("dropped") });
    try {
      show();
      return await promise;
    } finally {
      this.#offers.delete(key);
    }
  }

  async #setAlways(): Promise<void> {
    try {
      await this.#options.setAlways();
    } catch (failure) {
      // This download was allowed all the same.
      this.#options.error(`ferrocup.download could not be set: ${String(failure)}`);
    }
  }
}
