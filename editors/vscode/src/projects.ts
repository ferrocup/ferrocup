// Which versions of `ferr` the open documents need, and which documents belong to the server of each.

import type { NoVersion, Named } from "./version.ts";

/** What serves the documents of one version. */
export interface Runner {
  /** Documents of the version are another's now. */
  letGo(): void;
  /**
   * The documents of the version may have changed, and may be none now. `isNew` says that one that
   * failed is tried again, such as because a project names the version that named another before.
   */
  update(isNew: boolean): void;
  /** Starts nothing from now on. */
  wait(): void;
  /** Done once its server has ended. It starts nothing after that. */
  stop(): Promise<void>;
}

export interface ProjectsOptions {
  /** The folder of each open document that Ferrocup handles. */
  readonly folders: () => Iterable<string>;
  readonly find: (folder: string) => Promise<Named>;
  /** Makes what serves one version. `folders` gives the folders whose documents are its own now. */
  readonly run: (
    version: string,
    workers: number | undefined,
    folders: () => ReadonlySet<string>,
  ) => Runner;
  /** The files of a folder have no version. Called when that is news, and not at each look. */
  readonly noVersion: (problem: NoVersion) => void;
  readonly info: (text: string) => void;
}

interface Entry {
  readonly runner: Runner;
  folders: ReadonlySet<string>;
}

/**
 * All documents of one folder have the same closest `ferrocup.toml`, so a folder and not a document is
 * what belongs to a version.
 */
export class Projects {
  readonly #options: ProjectsOptions;
  readonly #entries = new Map<string, Entry>();
  /** What was found for each folder of the last look, as text. */
  #known: ReadonlyMap<string, string> = new Map();
  /** The version that each `ferrocup.toml` named when it was last read, or nothing. */
  readonly #versions = new Map<string, string | undefined>();
  /** The number of the newest look. The result of an older one is dropped. */
  #newest = 0;
  #workers: number | undefined;
  /** Every stop there was, so that a second one waits for the servers of the first too. */
  #stopped: Promise<unknown> = Promise.resolve();
  #isActive = false;

  constructor(options: ProjectsOptions) {
    this.#options = options;
  }

  /** Starts nothing until `start` is called. Called when the settings may have changed. */
  wait(): void {
    this.#isActive = false;
    this.#newest += 1;
    for (const { runner } of this.#entries.values()) {
      runner.wait();
    }
  }

  /** Serves the open documents from now on. Called when nothing else serves them. */
  async start(workers: number | undefined): Promise<void> {
    this.#workers = workers;
    this.#isActive = true;
    await this.look();
  }

  /** Tries again each version that failed. Called when a setting changed that it may rest on. */
  tryAgain(): void {
    for (const { runner } of this.#entries.values()) {
      runner.update(true);
    }
  }

  /** Stops every server. Done once each has ended. */
  async stop(): Promise<void> {
    this.wait();
    this.#known = new Map();
    this.#versions.clear();
    const runners = [...this.#entries.values()].map(({ runner }) => runner);
    this.#entries.clear();
    this.#stopped = Promise.all([this.#stopped, ...runners.map((runner) => runner.stop())]);
    await this.#stopped;
  }

  /**
   * Finds the version for each open document, and gives each to the server of its version. Called when
   * a document is opened, and when a `ferrocup.toml` is saved, made or deleted. It is not called when
   * one is closed: a file that takes another's place in a tab closes that one first, and the server
   * would be stopped and started for each file.
   */
  async look(): Promise<void> {
    if (!this.#isActive) {
      return;
    }
    this.#newest += 1;
    const current = this.#newest;
    const { folders: open, find, noVersion, info } = this.#options;
    const found = await Promise.all(
      [...new Set(open())].map(async (folder) => [folder, await find(folder)] as const),
    );
    if (current !== this.#newest) {
      return;
    }

    const known = new Map<string, string>();
    const needed = new Map<string, Set<string>>();
    /** The versions that a project names now, and did not before. */
    const isNew = new Set<string>();
    const read = new Map<string, string | undefined>();
    for (const [folder, named] of found) {
      const text = JSON.stringify(named);
      known.set(folder, text);
      const isNews = this.#known.get(folder) !== text;
      if (named.kind !== "version") {
        if (named.kind !== "noFile") {
          read.set(named.file, undefined);
        }
        if (isNews) {
          noVersion(named);
        }
        continue;
      }
      if (isNews) {
        info(`"${named.file}" names version ${named.version}, for the files in "${folder}"`);
      }
      const { file, version } = named;
      const isChanged = this.#versions.has(file) && this.#versions.get(file) !== version;
      if (isChanged || (isNews && this.#known.has(folder))) {
        isNew.add(version);
      }
      read.set(file, version);
      const folders = needed.get(named.version) ?? new Set();
      needed.set(named.version, folders.add(folder));
    }
    this.#known = known;
    for (const [file, version] of read) {
      this.#versions.set(file, version);
    }

    for (const version of needed.keys()) {
      if (!this.#entries.has(version)) {
        const made: Entry = {
          folders: new Set(),
          runner: this.#options.run(version, this.#workers, () => made.folders),
        };
        this.#entries.set(version, made);
      }
    }
    // Every server lets go of what is another's now before one takes it, so that no document ever has
    // two formatters.
    for (const [version, entry] of this.#entries) {
      const own = needed.get(version);
      entry.folders = new Set([...entry.folders].filter((folder) => own?.has(folder)));
      entry.runner.letGo();
    }
    for (const [version, entry] of this.#entries) {
      entry.folders = needed.get(version) ?? new Set();
      entry.runner.update(isNew.has(version));
    }
  }
}
