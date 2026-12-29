// The words of every notification, and the files that Ferrocup handles.

import type { PathProblem } from "./binary.ts";
import type { Obtained } from "./install.ts";
import { PROTOCOL_VERSIONS, type Reported } from "./protocol.ts";
import type { CopyProblem } from "./starter.ts";
import type { NoVersion } from "./version.ts";

/** A button of a notification. */
export type Button = "Create ferrocup.toml" | "Open Setting" | "Restart Server" | "Show Log";

export interface Message {
  readonly text: string;
  readonly buttons: readonly Button[];
  /** The setting that "Open Setting" opens, when it is not the path. */
  readonly setting?: "ferrocup.download" | "ferrocup.workers";
  /** The folder that "Create ferrocup.toml" writes the file in. */
  readonly createIn?: string;
  /** Whether it is a warning. */
  readonly isWarning?: boolean;
  /** Whether it is no problem at all. Any other message is an error. */
  readonly isNews?: boolean;
}

/** What a person is told when the path that is set names no `ferr` to start. */
export function pathMessage(problem: PathProblem, platform: NodeJS.Platform): Message {
  const example = platform === "win32" ? "C:\\tools\\ferr.exe" : "/usr/local/bin/ferr";
  switch (problem.kind) {
    case "notAbsolute":
      return {
        text: `ferrocup.path must be an absolute path, such as ${example}. It is "${problem.value}".`,
        buttons: ["Open Setting"],
      };
    case "noFile":
      return {
        text: `ferrocup.path is "${problem.path}", and no file is there.`,
        buttons: ["Open Setting"],
      };
    case "cannotRun":
      return {
        text: `ferrocup.path is "${problem.path}", which cannot be run: ${problem.reason}`,
        buttons: ["Open Setting", "Show Log"],
      };
  }
}

/** What a person is told when the number of workers is none. */
export function workersMessage(value: string): Message {
  return {
    text: `ferrocup.workers must be a whole number, such as 4, or 0 for as many as the system can run at once. It is ${value}.`,
    buttons: ["Open Setting"],
    setting: "ferrocup.workers",
  };
}

/** What a person is told when the program at the path did not open a session as `ferr lsp` does. */
export function noAnswerMessage(path: string): Message {
  return {
    text: `ferrocup.path is "${path}", and that program did not answer as ferr lsp does.`,
    buttons: ["Open Setting", "Restart Server", "Show Log"],
  };
}

/**
 * What a person is told when a server stopped too often to be started again. `which` says which one:
 * `at "<path>"`, or `of version <version>`.
 */
export function stoppedMessage(which: string): Message {
  return {
    text: `The Ferrocup server ${which} keeps stopping, so it is not started again.`,
    buttons: ["Restart Server", "Show Log"],
  };
}

/** How a server ended, for the log. The product document has the exit codes of `ferr lsp`. */
export function endText(code: number | null, signal: string | null): string {
  if (code === null) {
    return `was ended by ${signal}`;
  }
  const meanings: Readonly<Record<number, string>> = {
    0: "it was shut down",
    1: "it was stopped without a shutdown",
    2: "it can't use its arguments",
    3: "the stream of messages was broken",
    101: "Ferrocup itself failed",
  };
  const meaning = meanings[code];
  return `ended with exit code ${code}${meaning === undefined ? "" : `: ${meaning}`}`;
}

/** What a person is told when the extension does not work with the server that `ferr` started. */
export function protocolMessage(
  path: string,
  { protocolVersion, ferr }: Reported,
  supported: readonly number[] = PROTOCOL_VERSIONS,
): Message {
  const program = ferr === undefined ? `"${path}"` : `ferr ${ferr} at "${path}"`;
  return {
    text: `The Ferrocup extension cannot use ${program}. It ${fit(protocolVersion, supported)}.`,
    buttons: ["Open Setting", "Show Log"],
  };
}

/** What a server speaks, and what the extension works with. */
function fit(protocolVersion: number | undefined, supported: readonly number[]): string {
  const speaks =
    protocolVersion === undefined
      ? "reports no version of Ferrocup's protocol"
      : `speaks version ${protocolVersion} of Ferrocup's protocol`;
  const versions = `version${supported.length === 1 ? "" : "s"} ${supported.join(", ")}`;
  return `${speaks}, and the extension works with ${versions}`;
}

const OWN_FERR = "Set ferrocup.path to use a ferr of your own instead.";

/**
 * What a person is told when no version is known for a file. `example` is a version that exists, and
 * `createIn` the folder that a missing file is offered to be made in.
 */
export function noVersionMessage(problem: NoVersion, example: string, createIn?: string): Message {
  const line = `ferrocup-version = "${example}"`;
  const buttons = ["Show Log"] as const;
  switch (problem.kind) {
    case "noFile":
      return {
        text: `No ferrocup.toml applies to the files in "${problem.folder}", so Ferrocup does nothing with them. The ferrocup.toml of a project names the version of Ferrocup to use, with a line such as: ${line}`,
        ...(createIn === undefined
          ? { buttons }
          : { buttons: ["Create ferrocup.toml", ...buttons], createIn }),
      };
    case "noLine":
      return {
        text: `Ferrocup can't read which version to use from "${problem.file}", so it does nothing with the files there. The file needs a line of exactly this form, with the version that the project uses: ${line}`,
        buttons,
      };
    case "unreadable":
      return {
        text: `"${problem.file}" can't be read, so Ferrocup does nothing with the files there: ${problem.reason}`,
        buttons,
      };
  }
}

/** The offer of a download. `isOther` says that another build of the version was downloaded before. */
export function offerText(version: string, isOther: boolean): string {
  const why = isOther
    ? `The build of Ferrocup ${version} that was downloaded does not run on this system. Download the other one from GitHub?`
    : `Ferrocup ${version}, which the project names, is not installed. Download it from GitHub?`;
  return `${why} Or set ferrocup.path to use a ferr of your own instead.`;
}

/** What a person is told when a version is needed whose download was turned down. */
export function declinedMessage(version: string, asking: "ask" | "always"): Message {
  // One that failed before is offered with `always` too, so that is no way on then.
  const way = asking === "ask" ? 'Set ferrocup.download to "always" to have it now. ' : "";
  return {
    text: `Ferrocup ${version}, which the project names, is not installed. Its download was turned down, and is offered again once the window is reloaded. ${way}${OWN_FERR}`,
    buttons: ["Open Setting", "Show Log"],
    setting: "ferrocup.download",
  };
}

/** What a person is told when a version is needed that the settings forbid to download. */
export function neverMessage(version: string): Message {
  return {
    text: `Ferrocup ${version}, which the project names, is not installed, and ferrocup.download says never to download it. ${OWN_FERR}`,
    buttons: ["Open Setting", "Show Log"],
    setting: "ferrocup.download",
  };
}

/** What a person is told when a download gave no copy. */
export function notDownloadedMessage(
  problem: Exclude<Obtained, { readonly kind: "installed" | "noKeys" }>,
  version: string,
): Message {
  // Restart Server needs the version again, so the download is offered again.
  const buttons = ["Restart Server", "Open Setting", "Show Log"] as const;
  switch (problem.kind) {
    case "failed":
      return {
        text: `Ferrocup ${version} could not be downloaded: ${problem.reason}. Restart the server to try again. ${OWN_FERR}`,
        buttons,
      };
    case "notARelease":
      return {
        text: `What was downloaded as Ferrocup ${version} is not a release of Ferrocup, so it was deleted and nothing was run. Restart the server to try again. ${OWN_FERR}`,
        buttons,
      };
    case "notInstalled":
      return {
        text: `Ferrocup ${version} was downloaded, and could not be installed in "${problem.folder}": ${problem.reason}. Restart the server to try again. ${OWN_FERR}`,
        buttons,
      };
  }
}

/** What a person is told when there is no copy of a version that may be started. */
export function copyMessage(
  problem: Exclude<CopyProblem, { readonly kind: "notInstalled" }>,
  version: string,
): Message {
  const buttons = ["Open Setting", "Show Log"] as const;
  switch (problem.kind) {
    case "noKeys":
      return {
        text: `This build of the Ferrocup extension carries no key to check a release of Ferrocup with, so it runs none. ${OWN_FERR}`,
        buttons,
      };
    case "noBuild":
      return {
        text: `Ferrocup is not released for this kind of machine. ${OWN_FERR}`,
        buttons,
      };
    case "noCache":
      return {
        text: `The system names no folder that Ferrocup can be kept in. ${OWN_FERR}`,
        buttons,
      };
    case "movedAside":
      return {
        text: `The installed copy of Ferrocup ${version} is not the one that was released, so it was not started. It was moved to "${problem.movedTo}".`,
        buttons,
      };
    case "stuck":
      return {
        text: `The installed copy of Ferrocup ${version} is not the one that was released, so it was not started. It can't be moved away: ${problem.reason}. Close what uses "${problem.folder}", then restart the server. ${OWN_FERR}`,
        buttons: ["Restart Server", "Open Setting", "Show Log"],
      };
    case "unreadable":
      return {
        text: `The installed copy of Ferrocup ${version} can't be read, so it was not started: ${problem.reason}. ${OWN_FERR}`,
        buttons: ["Restart Server", "Open Setting", "Show Log"],
      };
  }
}

/** What a person is told when the system does not run an installed copy. */
export function copyNotRunMessage(version: string, binary: string, reason: string): Message {
  return {
    text: `Ferrocup ${version} at "${binary}" cannot be run: ${reason}. ${OWN_FERR}`,
    buttons: ["Open Setting", "Restart Server", "Show Log"],
  };
}

/** What a person is told when an installed copy did not open a session. */
export function copyNoAnswerMessage(version: string, binary: string): Message {
  return {
    text: `Ferrocup ${version} at "${binary}" did not answer as ferr lsp does. ${OWN_FERR}`,
    buttons: ["Open Setting", "Restart Server", "Show Log"],
  };
}

/** What a person is told when the extension does not work with the version that a project names. */
export function copyProtocolMessage(
  version: string,
  { protocolVersion }: Reported,
  supported: readonly number[] = PROTOCOL_VERSIONS,
): Message {
  return {
    text: `The Ferrocup extension cannot use Ferrocup ${version}, which the project names. It ${fit(protocolVersion, supported)}. Install a version of the extension that works with it, or change ferrocup-version in the project's ferrocup.toml.`,
    buttons: ["Show Log"],
  };
}

/** What a person is told when a command can't have the project's folder as its current one. */
export function noFolderMessage(folder: string, reason: string): Message {
  return { text: `Ferrocup can't run in "${folder}": ${reason}`, buttons: [] };
}

/** What a person is told when `ferr config` gave no settings. `reason` is what it said. */
export function configFailedMessage(target: string, reason: string): Message {
  return {
    text: `There are no settings to show for "${target}": ${reason}`,
    buttons: ["Show Log"],
  };
}

/** What a person is told when the settings that are shown are older than the text of the file. */
export function unsavedSettingsMessage(file: string): Message {
  return {
    text: `"${file}" has changes that are not saved, and the settings that are shown are without them.`,
    buttons: [],
    isWarning: true,
  };
}

/** What a person is told when one Format Project is not over yet. */
export const RUNNING: Message = {
  text: "Ferrocup is still formatting a project. Wait until it is done.",
  buttons: [],
  isWarning: true,
};

/** What a person is told when a file could not be saved. */
export function notSavedMessage(name: string): Message {
  return { text: `"${name}" was not saved, so nothing was formatted.`, buttons: [] };
}

/** What a person is told when no file would change. `summary` is what `ferr` said last. */
export function nothingToFormatMessage(
  folder: string,
  summary: string,
  isReported: boolean,
): Message {
  return isReported
    ? {
        text: `Nothing was formatted in "${folder}", and Ferrocup reported a problem there: ${summary}`,
        buttons: ["Show Log"],
        isWarning: true,
      }
    : { text: `Nothing to format in "${folder}": ${summary}`, buttons: [], isNews: true };
}

/** What a person is told once files may have been written. `summary` is what `ferr` said last. */
export function formattedMessage(
  folder: string,
  summary: string,
  how: "whole" | "reported" | "stopped" | "failed",
): Message {
  const end = summary === "" ? "." : `: ${summary}`;
  switch (how) {
    case "whole":
      return { text: `Formatted "${folder}"${end}`, buttons: [], isNews: true };
    case "reported":
      return {
        text: `Not all of "${folder}" was formatted, because Ferrocup reported a problem${end}`,
        buttons: ["Show Log"],
        isWarning: true,
      };
    case "stopped":
      return {
        text: `Stopped before all of "${folder}" was formatted${end}`,
        buttons: [],
        isWarning: true,
      };
    case "failed":
      return {
        text: `Ferrocup itself failed on a part of "${folder}", which is a bug. Other files may have been formatted${end}`,
        buttons: ["Show Log"],
      };
  }
}

/** What a person is told when `ferr fmt` wrote no file, for this reason. */
export function formatFailedMessage(folder: string, reason: string): Message {
  return { text: `"${folder}" could not be formatted: ${reason}`, buttons: ["Show Log"] };
}

/** What a person is told when a run that writes files ended in a way that `ferr` does not end by itself. */
export function brokenOffMessage(folder: string, reason: string): Message {
  return {
    text: `Formatting "${folder}" broke off, and some of its files may have been written: ${reason}`,
    buttons: ["Show Log"],
  };
}

/** What a person is told when a command is for a file on the disk, and the one in front is not. */
export const NOT_ON_DISK: Message = {
  text: "What is open in front is not a file on the disk, so Ferrocup has no settings for it.",
  buttons: [],
  isWarning: true,
};

/** What a person is told when there is no folder to write a file in. */
export const NO_OPEN_FOLDER: Message = {
  text: "Open the folder of a project first. Its ferrocup.toml goes there.",
  buttons: [],
  isWarning: true,
};

/** What a person is told when the file could not be written. */
export function notCreatedMessage(file: string, reason: string): Message {
  return { text: `"${file}" could not be created: ${reason}`, buttons: [] };
}

/** What a person is told when the editor failed in the command, such as in showing the file. */
export function createFailedMessage(reason: string): Message {
  return { text: `Create ferrocup.toml did not get to its end: ${reason}`, buttons: [] };
}

/** What a person is told when the `ferr` at the path does not print its version. */
export function noPrintedVersionMessage(path: string): Message {
  return {
    text: `ferrocup.path is "${path}", and that program did not print its version as ferr does.`,
    buttons: ["Open Setting", "Show Log"],
  };
}

/** What a person is told when a command has no project to work on. */
export const NO_FOLDER: Message = {
  text: "No folder and no file of a project is open.",
  buttons: [],
  isWarning: true,
};

/** What is asked of a document. */
export interface Document {
  readonly languageId: string;
  readonly fileName: string;
  readonly uri: { readonly scheme: string };
}

/** Whether a document is one that Ferrocup handles: a Java file or a `ferrocup.toml`, on disk. */
export function isHandled({ languageId, fileName, uri }: Document): boolean {
  return (
    uri.scheme === "file" && (languageId === "java" || /(^|[\\/])ferrocup\.toml$/.test(fileName))
  );
}
