// The command that formats a project: it counts what would change, asks, and runs `ferr fmt`.

import { COMMAND_LINES, THREADS } from "./command-lines.ts";
import { type Ended, type Ferr, howItEnded, said } from "./ferr.ts";
import {
  type Message,
  RUNNING,
  brokenOffMessage,
  formatFailedMessage,
  formattedMessage,
  notSavedMessage,
  nothingToFormatMessage,
} from "./messages.ts";
import type { Question } from "./question.ts";

/** A file that is open with changes that are not on the disk. */
export interface Unsaved {
  readonly name: string;
  /** Gives whether it was saved. */
  save(): PromiseLike<boolean>;
}

/** What the command needs of the editor. */
export interface FormatEditor {
  readonly platform: NodeJS.Platform;
  readonly run: Ferr["run"];
  /** The files of a project with unsaved changes that `ferr` reads. */
  readonly unsaved: (folder: string) => readonly Unsaved[];
  readonly ask: (question: Question) => PromiseLike<boolean>;
  /** Shows that something runs. With `canCancel`, the signal says that a person cancelled it. */
  readonly progress: <T>(
    title: string,
    canCancel: boolean,
    work: (signal: AbortSignal) => Promise<T>,
  ) => PromiseLike<T>;
  readonly show: (message: Message) => void;
}

export class FormatProject {
  readonly #editor: FormatEditor;
  #isRunning = false;

  constructor(editor: FormatEditor) {
    this.#editor = editor;
  }

  /** Formats a project. `pick` gives its folder, or nothing when there is none, which was told. */
  async run(pick: () => Promise<string | undefined>): Promise<void> {
    if (this.#isRunning) {
      this.#editor.show(RUNNING);
      return;
    }
    this.#isRunning = true;
    try {
      const folder = await pick();
      if (folder !== undefined) {
        await this.#format(folder);
      }
    } finally {
      this.#isRunning = false;
    }
  }

  async #format(folder: string): Promise<void> {
    const { platform, run, ask, progress, show } = this.#editor;
    if (!(await this.#isSaved(folder))) {
      return;
    }
    const checked = await progress(`Checking "${folder}"`, true, async (signal) => {
      const ran = await run(folder, line(COMMAND_LINES.check, folder), signal);
      return signal.aborted ? undefined : ran;
    });
    if (checked?.kind !== "ended") {
      return;
    }
    const count = checked.stdout.split("\n").filter((name) => name.trim() !== "").length;
    const isReported = checked.code === 3;
    if (checked.code !== 0 && checked.code !== 2 && !isReported) {
      show(formatFailedMessage(folder, reasonOf(checked)));
      return;
    }
    if (count === 0) {
      show(nothingToFormatMessage(folder, summary(checked), isReported));
      return;
    }
    if (!(await ask(formatQuestion(folder, count, isReported)))) {
      return;
    }
    // The check took a while, and a person may have typed meanwhile.
    if (!(await this.#isSaved(folder))) {
      return;
    }
    // Windows ends a program at once, which can leave a file with a part of its text. So it is started
    // there with no signal, which also has it go on when the window closes.
    const canCancel = platform !== "win32";
    const args = line(COMMAND_LINES.format, folder);
    const { ran, isCancelled } = await progress(
      `Formatting "${folder}"`,
      canCancel,
      async (signal) => ({
        ran: await run(folder, args, canCancel ? signal : undefined),
        isCancelled: signal.aborted,
      }),
    );
    if (ran.kind !== "ended") {
      return;
    }
    if (ran.code === 0 || ran.code === 3 || ran.code === 5) {
      const how = ran.code === 0 ? "whole" : ran.code === 3 ? "reported" : "stopped";
      show(formattedMessage(folder, summary(ran), how));
    } else if (ran.code === 101) {
      // It reports the failure last, after the line that counts the files. The log has both.
      show(formattedMessage(folder, "", "failed"));
    } else if (ran.code === 1) {
      show(formatFailedMessage(folder, reasonOf(ran)));
    } else if (isCancelled && ran.signal === "SIGINT") {
      // It was asked to stop before it was ready to be asked.
      show(formattedMessage(folder, "", "stopped"));
    } else {
      show(brokenOffMessage(folder, reasonOf(ran)));
    }
  }

  /** Whether nothing is unsaved any more. `ferr` reads and writes the files on the disk. */
  async #isSaved(folder: string): Promise<boolean> {
    const { unsaved, ask, show } = this.#editor;
    const files = unsaved(folder);
    if (files.length === 0) {
      return true;
    }
    if (!(await ask(saveQuestion(files.map(({ name }) => name))))) {
      return false;
    }
    for (const file of files) {
      if (!(await file.save())) {
        show(notSavedMessage(file.name));
        return false;
      }
    }
    return true;
  }
}

/**
 * The arguments of a run, with the number of workers when one is set. The folder is named, because
 * `ferr` with no path starts from the current folder with its links resolved, where another
 * `ferrocup.toml` may apply.
 */
function line(args: readonly string[], folder: string) {
  return (workers: number | undefined): readonly string[] => [
    ...args,
    ...(workers === undefined ? [] : [THREADS, String(workers)]),
    folder,
  ];
}

/**
 * The line in which `ferr` says at the end how it went. Its words may change, so nothing is read from
 * them. A line that starts with a space only explains the one before it.
 */
function summary({ stderr }: Ended): string {
  return stderr.split(/\r?\n/).findLast((text) => /^\S/.test(text)) ?? "";
}

/** Why a run did not do what it was started for. */
function reasonOf(ended: Ended): string {
  const words = said(ended);
  switch (ended.code) {
    case 1:
      return words ?? howItEnded(ended);
    case 4:
      return "its output could not be read";
    case 101:
      return "Ferrocup itself failed, which is a bug";
    default:
      // What it wrote may be about something else, such as a file that it reported.
      return `${howItEnded(ended)}${words === undefined ? "" : `. It said: ${words}`}`;
  }
}

/** The question whether to save. */
export function saveQuestion(names: readonly string[]): Question {
  const [first = ""] = names;
  const files = names.length === 1 ? `"${first}" has` : `${names.length} files of the project have`;
  return {
    text: `${files} unsaved changes. Save, and go on?`,
    detail: "Ferrocup formats the files on the disk.",
    button: "Save All",
  };
}

/** The question whether to write. */
export function formatQuestion(folder: string, count: number, isReported: boolean): Question {
  const files = count === 1 ? "1 file" : `${count} files`;
  const reported = isReported
    ? "Ferrocup reported a problem with others, which stay as they are. The log has the reasons. "
    : "";
  return {
    text: `${files} in "${folder}" would change. Format ${count === 1 ? "it" : "them"}?`,
    detail: `${reported}Undo in the editor does not bring the old text of them all back, so commit your work first.`,
    button: "Format",
  };
}
