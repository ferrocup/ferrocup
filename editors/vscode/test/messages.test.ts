import assert from "node:assert/strict";
import { test } from "node:test";

import type { PathProblem } from "../src/binary.ts";
import {
  endText,
  isHandled,
  noAnswerMessage,
  pathMessage,
  protocolMessage,
} from "../src/messages.ts";

test("each problem with the path has its words and its buttons", () => {
  const message = (problem: PathProblem) => pathMessage(problem, "linux");
  assert.deepEqual(message({ kind: "notSet" }), {
    text: "Ferrocup needs the path of ferr. Set ferrocup.path to it, such as /usr/local/bin/ferr.",
    buttons: ["Open Setting"],
  });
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
  assert.match(pathMessage({ kind: "notSet" }, "win32").text, /C:\\tools\\ferr\.exe/);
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

test("the end of a server is put in words", () => {
  assert.equal(endText(0, null), "ended with exit code 0: it was shut down");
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
