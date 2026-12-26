// The words of every notification, and the files that Ferrocup handles.

import type { PathProblem } from "./binary.ts";
import { PROTOCOL_VERSIONS, type Reported } from "./protocol.ts";
import type { CopyProblem } from "./starter.ts";
import type { NoVersion } from "./version.ts";

/** A button of a notification. */
export type Button = "Open Setting" | "Restart Server" | "Show Log";

export interface Message {
  readonly text: string;
  readonly buttons: readonly Button[];
  /** The setting that "Open Setting" opens, when it is not the path. */
  readonly setting?: "ferrocup.workers";
  /** Whether it is a warning. Any other message is an error. */
  readonly isWarning?: boolean;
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

/** What a person is told when no version is known for a file. `example` is a version that exists. */
export function noVersionMessage(problem: NoVersion, example: string): Message {
  const line = `ferrocup-version = "${example}"`;
  const buttons = ["Show Log"] as const;
  switch (problem.kind) {
    case "noFile":
      return {
        text: `No ferrocup.toml applies to the files in "${problem.folder}", so Ferrocup does nothing with them. The ferrocup.toml of a project names the version of Ferrocup to use, with a line such as: ${line}`,
        buttons,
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

/** What a person is told when there is no copy of a version that may be started. */
export function copyMessage(problem: CopyProblem, version: string): Message {
  const buttons = ["Open Setting", "Show Log"] as const;
  switch (problem.kind) {
    case "notInstalled":
      return {
        text: `Ferrocup ${version}, which the project names, is not installed. ${OWN_FERR}`,
        buttons,
      };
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
        text: `The installed copy of Ferrocup ${version} is not the one that was released, so it was not started. It can't be moved away: ${problem.reason}. Close what uses "${problem.folder}", then restart the server.`,
        buttons: ["Restart Server", "Show Log"],
      };
    case "unreadable":
      return {
        text: `The installed copy of Ferrocup ${version} can't be read, so it was not started: ${problem.reason}`,
        buttons: ["Restart Server", "Show Log"],
      };
  }
}

/** What a person is told when the system does not run an installed copy. */
export function copyNotRunMessage(version: string, binary: string, reason: string): Message {
  return {
    text: `Ferrocup ${version} at "${binary}" cannot be run: ${reason}`,
    buttons: ["Open Setting", "Restart Server", "Show Log"],
  };
}

/** What a person is told when an installed copy did not open a session. */
export function copyNoAnswerMessage(version: string, binary: string): Message {
  return {
    text: `Ferrocup ${version} at "${binary}" did not answer as ferr lsp does.`,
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
