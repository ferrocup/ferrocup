// The command that shows the settings for a file, which is what `ferr config` prints.

import * as path from "node:path";

import { COMMAND_LINES } from "./command-lines.ts";
import { type Ran, type Ferr, howItEnded, said } from "./ferr.ts";
import { type Message, configFailedMessage, unsavedSettingsMessage } from "./messages.ts";
import type { Named, NoVersion } from "./version.ts";

/** What the command needs of the editor. */
export interface SettingsEditor {
  readonly run: Ferr["run"];
  readonly find: (folder: string) => Promise<Named>;
  /** Whether a file is open with changes that are not on the disk. */
  readonly isUnsaved: (file: string) => boolean;
  /** Shows the text in a tab that can't be edited. `name` is the file or folder that it is for. */
  readonly display: (name: string, text: string) => PromiseLike<void>;
  readonly noVersion: (problem: NoVersion) => void;
  readonly show: (message: Message) => void;
}

/** Shows the settings for a path. `folder` is the folder that it is in, or the path itself. */
export async function showSettings(
  target: string,
  folder: string,
  { run, find, isUnsaved, display, noVersion, show }: SettingsEditor,
): Promise<void> {
  const named = await find(folder);
  if (named.kind === "noFile") {
    noVersion(named);
    return;
  }
  // Paths are printed from the current folder.
  const ran: Ran = await run(path.dirname(named.file), () => [...COMMAND_LINES.settings, target]);
  if (ran.kind !== "ended") {
    return;
  }
  if (ran.code !== 0) {
    show(configFailedMessage(target, said(ran) ?? howItEnded(ran)));
    return;
  }
  await display(target, ran.stdout);
  if (isUnsaved(named.file)) {
    show(unsavedSettingsMessage(named.file));
  }
}
