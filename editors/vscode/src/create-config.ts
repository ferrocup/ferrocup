// The command that writes a `ferrocup.toml` with its two required lines. It never replaces a file.

import { lstat, writeFile } from "node:fs/promises";
import * as path from "node:path";

import {
  type Message,
  NO_OPEN_FOLDER,
  createFailedMessage,
  notCreatedMessage,
} from "./messages.ts";
import type { Question } from "./question.ts";
import type { Named } from "./version.ts";

/** The versions of Java with long-term support that Ferrocup reads, newest first, */
const LONG_TERM = [25, 21, 17, 11, 8];
/** and the others. */
const OTHERS = [27, 26, 24, 23, 22, 20, 19, 18, 16, 15, 14, 13, 12, 10, 9];

export interface JavaVersion {
  readonly label: string;
  readonly description: string;
  readonly version: number;
}

/** What a person picks from, in this order. */
export const JAVA_VERSIONS: readonly JavaVersion[] = [...LONG_TERM, ...OTHERS].map((version) => ({
  label: `Java ${version}`,
  description: LONG_TERM.includes(version) ? "Long-term support" : "",
  version,
}));

/** What the command needs of the editor. */
export interface CreateEditor {
  /** The folders that are open. */
  readonly open: readonly string[];
  readonly pickFolder: (folders: readonly string[]) => PromiseLike<string | undefined>;
  readonly pickJava: (
    versions: readonly JavaVersion[],
  ) => PromiseLike<{ readonly version: number } | undefined>;
  readonly find: (folder: string) => Promise<Named>;
  readonly ask: (question: Question) => PromiseLike<boolean>;
  /** The version of Ferrocup to name, or nothing when there is none, which a person was told. */
  readonly ferrocup: (folder: string) => Promise<string | undefined>;
  /** Shows a file. */
  readonly show: (file: string) => PromiseLike<void>;
  readonly say: (message: Message) => void;
}

/**
 * Creates the file in a folder, which a person picks when none is given and several are open. It never
 * fails, because nobody would see that of a button.
 */
export async function createConfig(editor: CreateEditor, given?: string): Promise<void> {
  try {
    await create(editor, given);
  } catch (error) {
    editor.say(createFailedMessage(String((error as Error).message)));
  }
}

async function create(editor: CreateEditor, given: string | undefined): Promise<void> {
  const { open, pickFolder, pickJava, find, ask, ferrocup, show, say } = editor;
  if (given === undefined && open.length === 0) {
    say(NO_OPEN_FOLDER);
    return;
  }
  const folder = given ?? (open.length === 1 ? open[0] : await pickFolder(open));
  if (folder === undefined) {
    return;
  }
  const file = path.join(folder, "ferrocup.toml");
  if (await isThere(file)) {
    await show(file);
    return;
  }
  const above = await find(folder);
  if (above.kind !== "noFile" && !(await ask(aboveQuestion(folder, above.file)))) {
    return;
  }
  const version = await ferrocup(folder);
  if (version === undefined) {
    return;
  }
  const java = await pickJava(JAVA_VERSIONS);
  if (java === undefined) {
    return;
  }
  const text = `ferrocup-version = "${version}"\njava-version = ${java.version}\n`;
  try {
    // With this flag the system refuses when something has that name by now, also a link to nothing.
    await writeFile(file, text, { flag: "wx" });
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== "EEXIST") {
      say(notCreatedMessage(file, String((error as Error).message)));
      return;
    }
  }
  await show(file);
}

/** The version in what `ferr --version` prints. */
export function printedVersion(text: string): string | undefined {
  return /^ferr ([0-9]+\.[0-9]+\.[0-9]+)\r?\n?$/.exec(text)?.[1];
}

function aboveQuestion(folder: string, file: string): Question {
  return {
    text: `"${file}" already applies to "${folder}". Create another ferrocup.toml there?`,
    detail:
      "The new file takes nothing from the one above it, so the folder would have settings of its own.",
    button: "Create",
  };
}

/** Whether something has a name, whatever it is. What can't be looked at is left to the write. */
async function isThere(file: string): Promise<boolean> {
  return lstat(file).then(
    () => true,
    () => false,
  );
}
