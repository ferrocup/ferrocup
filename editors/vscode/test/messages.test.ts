import assert from "node:assert/strict";
import { test } from "node:test";

import type { PathProblem } from "../src/binary.ts";
import {
  copyMessage,
  copyNoAnswerMessage,
  copyNotRunMessage,
  copyProtocolMessage,
  declinedMessage,
  endText,
  isHandled,
  neverMessage,
  noAnswerMessage,
  noVersionMessage,
  notDownloadedMessage,
  offerText,
  pathMessage,
  protocolMessage,
  stoppedMessage,
  workersMessage,
} from "../src/messages.ts";
import type { CopyProblem } from "../src/starter.ts";
import { VERSION_LINE } from "../src/version.ts";

test("each problem with the path has its words and its buttons", () => {
  const message = (problem: PathProblem) => pathMessage(problem, "linux");
  assert.deepEqual(message({ kind: "notAbsolute", value: "bin/ferr" }), {
    text: 'ferrocup.path must be an absolute path, such as /usr/local/bin/ferr. It is "bin/ferr".',
    buttons: ["Open Setting"],
  });
  assert.deepEqual(message({ kind: "noFile", path: "/a/ferr" }), {
    text: 'ferrocup.path is "/a/ferr", and no file is there.',
    buttons: ["Open Setting"],
  });
  assert.deepEqual(message({ kind: "cannotRun", path: "/a/ferr", reason: "EACCES: denied" }), {
    text: 'ferrocup.path is "/a/ferr", which cannot be run: EACCES: denied',
    buttons: ["Open Setting", "Show Log"],
  });
});

test("on Windows the example is a path of Windows", () => {
  assert.match(
    pathMessage({ kind: "notAbsolute", value: "ferr" }, "win32").text,
    /C:\\tools\\ferr\.exe/,
  );
});

test("a program that does not answer is named by its path", () => {
  assert.deepEqual(noAnswerMessage("/bin/ls"), {
    text: 'ferrocup.path is "/bin/ls", and that program did not answer as ferr lsp does.',
    buttons: ["Open Setting", "Restart Server", "Show Log"],
  });
});

test("a server that the extension does not work with is named with what it reported", () => {
  assert.deepEqual(protocolMessage("/a/ferr", { protocolVersion: 3, ferr: "1.2.3" }, [1, 2]), {
    text: `The Ferrocup extension cannot use ferr 1.2.3 at "/a/ferr". It speaks version 3 of Ferrocup's protocol, and the extension works with versions 1, 2.`,
    buttons: ["Open Setting", "Show Log"],
  });
  assert.equal(
    protocolMessage("/a/ferr", { ferr: "1.2.3" }, [1]).text,
    `The Ferrocup extension cannot use ferr 1.2.3 at "/a/ferr". It reports no version of Ferrocup's protocol, and the extension works with version 1.`,
  );
  assert.equal(
    protocolMessage("/a/other", {}, [1]).text,
    `The Ferrocup extension cannot use "/a/other". It reports no version of Ferrocup's protocol, and the extension works with version 1.`,
  );
});

test("a server that keeps stopping is named", () => {
  assert.deepEqual(stoppedMessage('at "/a/ferr"'), {
    text: 'The Ferrocup server at "/a/ferr" keeps stopping, so it is not started again.',
    buttons: ["Restart Server", "Show Log"],
  });
});

test("a number of workers that is none is shown, with the setting to open", () => {
  assert.deepEqual(workersMessage('"four"'), {
    text: 'ferrocup.workers must be a whole number, such as 4, or 0 for as many as the system can run at once. It is "four".',
    buttons: ["Open Setting"],
    setting: "ferrocup.workers",
  });
});

test("a version that the extension does not work with is named with the two ways out", () => {
  assert.equal(
    copyProtocolMessage("1.2.3", { protocolVersion: 2, ferr: "1.2.3" }, [1]).text,
    "The Ferrocup extension cannot use Ferrocup 1.2.3, which the project names. It speaks version 2 of Ferrocup's protocol, and the extension works with version 1. Install a version of the extension that works with it, or change ferrocup-version in the project's ferrocup.toml.",
  );
});

test("a file with no version to read is told of with the form of the line", () => {
  const line = 'ferrocup-version = "0.3.0"';
  const noFile = noVersionMessage({ kind: "noFile", folder: "/p" }, "0.3.0").text;
  assert.ok(noFile.includes('"/p"') && noFile.endsWith(line), noFile);
  const noLine = noVersionMessage({ kind: "noLine", file: "/p/ferrocup.toml" }, "0.3.0").text;
  assert.ok(noLine.includes('"/p/ferrocup.toml"') && noLine.endsWith(line), noLine);
  // What a person is told to write is what is read.
  assert.equal(VERSION_LINE.exec(line)?.[1], "0.3.0");
  const problem = { kind: "unreadable", file: "/p/ferrocup.toml", reason: "EACCES" } as const;
  assert.match(noVersionMessage(problem, "0.3.0").text, /"\/p\/ferrocup\.toml" .*: EACCES$/);
});

test("each reason for not starting a copy has its words", () => {
  const folder = "/c/ferr/1.2.3/t";
  const said = (problem: Exclude<CopyProblem, { kind: "notInstalled" }>): string =>
    copyMessage(problem, "1.2.3").text;
  assert.match(said({ kind: "noKeys" }), /carries no key .* Set ferrocup\.path/);
  assert.match(said({ kind: "noBuild" }), /not released for this kind .* Set ferrocup\.path/);
  assert.match(said({ kind: "noCache" }), /names no folder .* Set ferrocup\.path/);
  assert.match(
    said({ kind: "movedAside", folder, movedTo: "/c/.bad" }),
    /not started.*"\/c\/\.bad"/,
  );
  assert.match(said({ kind: "stuck", folder, reason: "EBUSY" }), /not started.*EBUSY.*"\/c\/ferr/);
  assert.match(said({ kind: "unreadable", folder, reason: "EACCES" }), /not started: EACCES\. /);
});

test("each message of a copy that no download would change names the other way, with its button", () => {
  const folder = "/c/ferr/1.2.3/t";
  for (const { text, buttons } of [
    copyMessage({ kind: "stuck", folder, reason: "EBUSY" }, "1.2.3"),
    copyMessage({ kind: "unreadable", folder, reason: "EACCES" }, "1.2.3"),
    copyNotRunMessage("1.2.3", `${folder}/ferr`, "EACCES"),
    copyNoAnswerMessage("1.2.3", `${folder}/ferr`),
  ]) {
    assert.match(
      text,
      /Ferrocup 1\.2\.3 .* Set ferrocup\.path to use a ferr of your own instead\.$/,
    );
    assert.ok(buttons.includes("Open Setting"), text);
  }
});

test("the offer, and each reason for no download, names the version and the other way", () => {
  const texts = [
    offerText("1.2.3", false),
    offerText("1.2.3", true),
    declinedMessage("1.2.3", "ask").text,
    neverMessage("1.2.3").text,
    ...(
      [
        { kind: "failed", reason: "GitHub answered 404" },
        { kind: "notARelease" },
        { kind: "notInstalled", folder: "/c/ferr/1.2.3/t", reason: "ENOSPC" },
      ] as const
    ).map((problem) => notDownloadedMessage(problem, "1.2.3").text),
  ];
  for (const text of texts) {
    assert.match(text, /Ferrocup 1\.2\.3\b.* set ferrocup\.path/i);
  }
  assert.match(texts[0] ?? "", /Download it from GitHub\?/);
  assert.match(texts[1] ?? "", /does not run on this system\. Download the other one/);
  assert.match(texts[2] ?? "", /Set ferrocup\.download to "always"/);
  assert.doesNotMatch(declinedMessage("1.2.3", "always").text, /ferrocup\.download/);
  assert.match(texts[3] ?? "", /ferrocup\.download says never/);
  assert.match(texts[4] ?? "", /could not be downloaded: GitHub answered 404\. Restart/);
  assert.match(texts[5] ?? "", /not a release of Ferrocup, so it was deleted/);
  assert.match(texts[6] ?? "", /"\/c\/ferr\/1\.2\.3\/t": ENOSPC\./);
});

test("the end of a server is put in words", () => {
  assert.equal(endText(0, null), "ended with exit code 0: it was shut down");
  assert.equal(endText(1, null), "ended with exit code 1: it was stopped without a shutdown");
  assert.equal(endText(2, null), "ended with exit code 2: it can't use its arguments");
  assert.equal(endText(3, null), "ended with exit code 3: the stream of messages was broken");
  assert.equal(endText(101, null), "ended with exit code 101: Ferrocup itself failed");
  assert.equal(endText(42, null), "ended with exit code 42");
  assert.equal(endText(null, "SIGKILL"), "was ended by SIGKILL");
});

test("Ferrocup handles Java files and ferrocup.toml files on disk", () => {
  const document = (fileName: string, languageId: string, scheme = "file") => ({
    fileName,
    languageId,
    uri: { scheme },
  });
  assert.ok(isHandled(document("/p/A.java", "java")));
  assert.ok(isHandled(document("/p/A.txt", "java")));
  assert.ok(isHandled(document("/p/ferrocup.toml", "plaintext")));
  assert.ok(isHandled(document("C:\\p\\ferrocup.toml", "toml")));
  assert.ok(!isHandled(document("/p/my-ferrocup.toml", "toml")));
  assert.ok(!isHandled(document("/p/ferrocup.toml/a.txt", "plaintext")));
  assert.ok(!isHandled(document("Untitled-1", "java", "untitled")));
  assert.ok(!isHandled(document("/p/A.java", "java", "git")));
});
