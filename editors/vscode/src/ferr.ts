// Running `ferr` for a command, to its end. Which `ferr` that is, is decided as for a server: the one at
// the path that is set, or the checked copy of the version that the project names.

import * as path from "node:path";

import type { Met } from "./downloads.ts";
import { COMMAND_LINES } from "./command-lines.ts";
import { type Failure, pathFailure, versionCause, versionFailure } from "./failures.ts";
import type { Program } from "./finder.ts";
import { NoFolder, type Process, launch } from "./launch.ts";
import { copyNotRunMessage, noFolderMessage } from "./messages.ts";
import type { Target } from "./signature.ts";
import type { Starter } from "./starter.ts";
import type { Named, NoVersion } from "./version.ts";

/** A run that ended, by itself or by a signal. */
export interface Ended {
  readonly kind: "ended";
  readonly code: number | null;
  readonly signal: string | null;
  readonly stdout: string;
  readonly stderr: string;
}

/** What came of a run. A person was told why one `failed`, and one that was `cancelled` never started. */
export type Ran = Ended | { readonly kind: "failed" } | { readonly kind: "cancelled" };

const FAILED = { kind: "failed" } as const;
const CANCELLED = { kind: "cancelled" } as const;

/** How often one run is started: a copy may have to be downloaded, and another build tried. */
const STARTS = 4;

/** The most characters of what `ferr` wrote that a notification shows. The log has them all. */
const MOST_SAID = 500;

export interface FerrOptions {
  readonly platform: NodeJS.Platform;
  /** What the settings say to run, or `undefined` when they can't be used, which a person was told. */
  readonly program: () => Promise<Program | undefined>;
  readonly find: (folder: string) => Promise<Named>;
  readonly starter: (version: string) => Starter;
  /** Gets a build that is not installed, as for a server. */
  readonly get: (version: string, target: Target) => Promise<Met>;
  /** Tells a person of a failure, also when they were told of it before: they asked for the run. */
  readonly tell: (failure: Failure) => void;
  readonly noVersion: (problem: NoVersion) => void;
  /** Forgets which failures were told whose cause starts with this. */
  readonly forget: (cause: string) => void;
  readonly info: (text: string) => void;
  /** The tests give one that starts another program. */
  readonly launch?: typeof launch;
}

export class Ferr {
  readonly #options: FerrOptions;
  readonly #launch: typeof launch;
  /** How many runs need a copy of each version. */
  readonly #needs = new Map<string, number>();
  readonly #closing = new AbortController();

  constructor(options: FerrOptions) {
    this.#options = options;
    this.#launch = options.launch ?? launch;
  }

  /** Whether a run needs a copy of a version. */
  isNeeded(version: string): boolean {
    return (this.#needs.get(version) ?? 0) > 0;
  }

  /** Interrupts every run that may be interrupted, and starts none from now on. */
  dispose(): void {
    this.#closing.abort();
  }

  /**
   * Runs the `ferr` for a folder there. `line` gives the arguments, from the number of workers that is
   * set. A run with no `signal` is never interrupted once it started, also not by the window closing.
   * One with a `signal` is asked to stop as Ctrl-C asks, and what it says then is given as ever.
   */
  async run(
    folder: string,
    line: (workers: number | undefined) => readonly string[],
    signal?: AbortSignal,
  ): Promise<Ran> {
    const { program: read, find, noVersion, forget } = this.#options;
    const program = await read();
    if (program === undefined) {
      return FAILED;
    }
    const args = line(program.workers);
    if (program.path !== undefined) {
      return this.runAt(program.path, folder, args, signal);
    }
    const named = await find(folder);
    if (named.kind !== "version") {
      noVersion(named);
      return FAILED;
    }
    const { version } = named;
    forget(versionCause(version));
    this.#needs.set(version, (this.#needs.get(version) ?? 0) + 1);
    try {
      const ran = await this.#runVersion(version, folder, args, signal);
      if (ran !== "noCopy") {
        return ran;
      }
    } finally {
      this.#needs.set(version, (this.#needs.get(version) ?? 1) - 1);
    }
    // A person may have set a path while the offer of the download waited.
    const now = await read();
    return now?.path === undefined
      ? FAILED
      : this.runAt(now.path, folder, line(now.workers), signal);
  }

  /**
   * What the `ferr` at the path that is set prints for `--version`, `notSet` when each project names the
   * version, or nothing when that is not to be had, which a person was told unless it `ended`.
   */
  async printed(
    folder: string,
  ): Promise<"notSet" | undefined | { readonly path: string; readonly ran: Ended }> {
    const program = await this.#options.program();
    if (program === undefined) {
      return undefined;
    }
    const { path } = program;
    if (path === undefined) {
      return "notSet";
    }
    const ran = await this.runAt(path, folder, COMMAND_LINES.version);
    return ran.kind === "ended" ? { path, ran } : undefined;
  }

  /** Runs the program at the path that is set. */
  async runAt(
    program: string,
    folder: string,
    args: readonly string[],
    signal?: AbortSignal,
  ): Promise<Ran> {
    if (this.#isOver(signal)) {
      return CANCELLED;
    }
    let child: Process;
    try {
      child = await this.#launch(program, args, { folder, outlives: signal === undefined });
    } catch (error) {
      const { platform, tell } = this.#options;
      if (!this.#isFolderAtFault(error)) {
        tell(pathFailure(program, { kind: "notLaunched", error }, platform));
      }
      return FAILED;
    }
    return this.#end(child, program, args, folder, signal);
  }

  async #runVersion(
    version: string,
    folder: string,
    args: readonly string[],
    signal: AbortSignal | undefined,
  ): Promise<Ran | "noCopy"> {
    const { tell } = this.#options;
    const starter = this.#options.starter(version);
    const isWanted = (): boolean => !this.#isOver(signal);
    for (let start = 0; start < STARTS; start += 1) {
      let child: Process;
      try {
        child = await starter.launch(isWanted, args, { folder, outlives: signal === undefined });
      } catch (error) {
        if (!isWanted()) {
          return CANCELLED;
        }
        // It says nothing of the build, so no other one is tried.
        if (this.#isFolderAtFault(error)) {
          return FAILED;
        }
        const next = await this.#afterFailure(version, error, starter, signal);
        if (next !== "again") {
          return next;
        }
        continue;
      }
      const build = starter.tried;
      const ended = await this.#end(child, starter.binary ?? "", args, folder, signal);
      if (!mayBeUnloaded(ended) || !starter.isInDoubt()) {
        if (ended.code !== null) {
          starter.opened();
        }
        return ended;
      }
      if (!isWanted()) {
        return ended;
      }
      // Otherwise a server or another command turned to the other build meanwhile.
      if (starter.target === build) {
        let trial: Ended;
        try {
          trial = await this.#try(starter, isWanted, signal);
        } catch (error) {
          if (!isWanted()) {
            return ended;
          }
          const next = await this.#afterFailure(version, error, starter, signal);
          if (next !== "again") {
            return next;
          }
          continue;
        }
        if (trial.code === 0) {
          starter.opened();
          return ended;
        }
        // One that was stopped says nothing of the build.
        if (!mayBeUnloaded(trial) || !isWanted() || !starter.didNotStart()) {
          return ended;
        }
      }
      this.#info(
        `The system did not run "${starter.binary}", so another build is used from now on`,
      );
    }
    const message = copyNotRunMessage(version, starter.binary ?? "", "it was tried several times");
    tell({ cause: `${versionCause(version)}cannotRun`, message });
    return FAILED;
  }

  /**
   * Runs a copy with `--version`, to find out whether it runs here at all. A glibc build that Linux
   * can't load ends with a code that `ferr` gives for arguments too, and these can't be wrong. What it
   * prints is not read.
   */
  async #try(
    starter: Starter,
    isWanted: () => boolean,
    signal: AbortSignal | undefined,
  ): Promise<Ended> {
    const args = COMMAND_LINES.version;
    // The folder of the project may be gone by now, and the copy's own was just used.
    const folder = path.dirname(starter.binary ?? "");
    const child = await starter.launch(isWanted, args, { folder });
    return this.#end(child, starter.binary ?? "", args, folder, signal);
  }

  /** What follows when no copy was started: another try, once there is another copy to start. */
  async #afterFailure(
    version: string,
    error: unknown,
    starter: Starter,
    signal: AbortSignal | undefined,
  ): Promise<"again" | "noCopy" | Ran> {
    const { get, tell } = this.#options;
    const problem = { kind: "notLaunched", error } as const;
    const { failure, next } = await versionFailure(version, problem, starter);
    if (failure !== undefined) {
      tell(failure);
    }
    if (next === "tryOther") {
      this.#info(
        `The system did not run "${starter.binary}", so another build is used from now on`,
      );
      return "again";
    }
    const { target } = starter;
    if (next !== "get" || target === undefined) {
      return FAILED;
    }
    // An offer may stay without an answer for hours, so a run that is cancelled does not wait for it.
    const met = await Promise.race([get(version, target), this.#over(signal)]);
    if (met === "over") {
      return CANCELLED;
    }
    // While it waited, a server may have shown that the system needs the other build.
    return met === true || starter.target !== target ? "again" : "noCopy";
  }

  /** Whether a start failed for the folder that it was to run in, which a person is told then. */
  #isFolderAtFault(error: unknown): boolean {
    if (!(error instanceof NoFolder)) {
      return false;
    }
    const { folder, reason } = error;
    this.#options.tell({ cause: `folder ${folder}`, message: noFolderMessage(folder, reason) });
    return true;
  }

  /** Writes to the log. It throws once it is disposed, which it is soon after the window closed. */
  #info(text: string): void {
    try {
      this.#options.info(text);
    } catch (error) {
      if (!this.#closing.signal.aborted) {
        throw error;
      }
    }
  }

  #isOver(signal: AbortSignal | undefined): boolean {
    return this.#closing.signal.aborted || signal?.aborted === true;
  }

  /** Done once a run is cancelled, or the window closes. */
  #over(signal: AbortSignal | undefined): Promise<"over"> {
    return new Promise((resolve) => {
      if (this.#isOver(signal)) {
        resolve("over");
      }
      for (const one of [this.#closing.signal, signal]) {
        one?.addEventListener("abort", () => resolve("over"), { once: true });
      }
    });
  }

  /** Waits for a program to end, and gives what it wrote. */
  async #end(
    child: Process,
    program: string,
    args: readonly string[],
    folder: string,
    signal: AbortSignal | undefined,
  ): Promise<Ended> {
    this.#info(`Started "${program}" ${args.join(" ")}, process ${child.pid}, in "${folder}"`);
    if (signal !== undefined) {
      // Windows has no such signal, and ends the program at once.
      void this.#over(signal).then(() => child.kill("SIGINT"));
    }
    const output: Buffer[] = [];
    const errors: Buffer[] = [];
    child.stdout.on("data", (data: Buffer) => output.push(data));
    child.stderr.on("data", (data: Buffer) => errors.push(data));
    child.stdin.end();
    return new Promise((resolve) => {
      child.once("close", (code, ending) => {
        const stderr = Buffer.concat(errors).toString();
        const how = code === null ? `was ended by ${ending}` : `ended with exit code ${code}`;
        this.#info(
          `Process ${child.pid} ${how}${stderr === "" ? "" : `. It said:\n${stderr.trimEnd()}`}`,
        );
        const stdout = Buffer.concat(output).toString();
        resolve({ kind: "ended", code, signal: ending, stdout, stderr });
      });
    });
  }
}

/** How a run ended. */
export function howItEnded({ code, signal }: Ended): string {
  return code === null ? `it was ended by ${signal}` : `it ended with exit code ${code}`;
}

/**
 * What a run wrote to standard error, as one line that is cut at a limit, or nothing when it wrote
 * nothing. A warning can come before what went wrong, and the words of `ferr` may change, so no line of
 * it is picked.
 */
export function said({ stderr }: Ended): string | undefined {
  // Longer than what is shown, and cut before the work.
  const text = stderr
    .slice(0, 10 * MOST_SAID)
    .trim()
    .replaceAll(/\s*[\r\n]+\s*/g, " ");
  // By characters, so that none is cut in two.
  const characters = [...text];
  const cut = characters.slice(0, MOST_SAID).join("");
  return text === "" ? undefined : characters.length > MOST_SAID ? `${cut} …` : cut;
}

/** Whether a run ended as one does that the system's loader refused: with 1, or as from a shell. */
function mayBeUnloaded({ code }: Ended): boolean {
  return code === 1 || code === 127;
}
