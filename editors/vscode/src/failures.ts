// What a person is told when a server is not used, and for which cause, so that it is told once.

import {
  type Message,
  copyMessage,
  copyNoAnswerMessage,
  copyNotRunMessage,
  copyProtocolMessage,
  noAnswerMessage,
  noVersionMessage,
  pathMessage,
  protocolMessage,
} from "./messages.ts";
import { type Problem, reasonOf } from "./server.ts";
import { NoCopy, type Starter } from "./starter.ts";
import type { NoVersion } from "./version.ts";

export interface Failure {
  readonly cause: string;
  readonly message: Message;
  /** What the log says, when it is not the text of the message. */
  readonly logged?: string;
}

/** For the `ferr` at the path that is set. */
export function pathFailure(path: string, problem: Problem, platform: NodeJS.Platform): Failure {
  switch (problem.kind) {
    case "notLaunched": {
      const reason = reasonOf(problem.error);
      const message = pathMessage({ kind: "cannotRun", path, reason }, platform);
      return { cause: `cannotRun ${path}`, message };
    }
    case "noAnswer":
      return { cause: `noAnswer ${path}`, message: noAnswerMessage(path) };
    case "protocol": {
      const { protocolVersion, ferr } = problem.reported;
      return {
        cause: `protocol ${path} ${protocolVersion} ${ferr}`,
        message: protocolMessage(path, problem.reported),
      };
    }
  }
}

/**
 * For the files of a folder that have no version. A project of Java has a folder for each package, so
 * a person is told of the open folder once, and the log has the files' own. `openFolder` gives the
 * open folder that a folder is in, if any, and `example` is a version that exists.
 */
export function noVersionFailure(
  problem: NoVersion,
  example: string,
  openFolder: (folder: string) => string | undefined,
): Failure {
  if (problem.kind !== "noFile") {
    const message = noVersionMessage(problem, example);
    return { cause: `${problem.kind} ${problem.file}`, message };
  }
  // Outside an open folder it is unknown where the project starts, so no file is offered there.
  const open = openFolder(problem.folder);
  const folder = open ?? problem.folder;
  return {
    cause: `${problem.kind} ${folder}`,
    message: noVersionMessage({ ...problem, folder }, example, open),
    logged: noVersionMessage(problem, example).text,
  };
}

/** What the cause of each failure of one version starts with. */
export function versionCause(version: string): string {
  return `version ${version} `;
}

/** What follows when the installed copy of a version is not used. */
export interface Outcome {
  /** What a person is told, if anything. */
  readonly failure?: Failure;
  /** Whether another build is to be tried, or this one is to be got, as there is no copy now. */
  readonly next?: "tryOther" | "get";
}

/** For the installed copy of a version. */
export async function versionFailure(
  version: string,
  problem: Problem,
  starter: Starter,
): Promise<Outcome> {
  const failure = (kind: string, message: Message): Outcome => ({
    failure: { cause: `${versionCause(version)}${kind}`, message },
  });
  if (problem.kind === "protocol") {
    return failure("protocol", copyProtocolMessage(version, problem.reported));
  }
  if (problem.kind === "notLaunched" && problem.error instanceof NoCopy) {
    const { problem: why } = problem.error;
    if (why.kind === "notInstalled") {
      return { next: "get" };
    }
    const message = copyMessage(why, version);
    if (why.kind === "movedAside") {
      return { ...failure(why.kind, message), next: "get" };
    }
    // Without a key, a build or a place it is the same for every version.
    const isForAll = why.kind === "noKeys" || why.kind === "noBuild" || why.kind === "noCache";
    return isForAll ? { failure: { cause: why.kind, message } } : failure(why.kind, message);
  }
  const { binary = "" } = starter;
  // On Linux a build that the system can't load ends before it answers, or does not start at all.
  if ((problem.kind === "notLaunched" || (await problem.endedItself)) && starter.didNotStart()) {
    return { next: "tryOther" };
  }
  return problem.kind === "notLaunched"
    ? failure("cannotRun", copyNotRunMessage(version, binary, reasonOf(problem.error)))
    : failure("noAnswer", copyNoAnswerMessage(version, binary));
}
