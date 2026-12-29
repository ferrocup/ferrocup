// The tests that run inside a real VS Code. `run.ts` starts it, and says there what each session is for.
// What `ferr fmt` gives is what VS Code must save, and no test has that written down, so these stay
// right when the layout changes.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  appendFileSync,
  chmodSync,
  existsSync,
  globSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import * as path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

import * as vscode from "vscode";

import { notifications, press } from "./page.ts";
import { FAKE_VERSION, fakeServer, slowFerr } from "./fake-server.ts";
import { RELEASED } from "./releases.ts";

/** What `run.ts` hands to the tests. */
export interface Task {
  readonly session: string;
  readonly ferr: string;
  readonly node: string;
  /** The folder of the user data of this VS Code. */
  readonly user: string;
  /** The folder that is open. */
  readonly project: string;
  /** The cases of the formatter. */
  readonly cases: string;
  /** The version for `ferrocup-version`. */
  readonly version: string;
  /** The cache directory, in a session with installed copies. */
  readonly cache: string;
  /** The build of `ferr` for this machine. */
  readonly target: string;
  /** The file that has a line for each request, in the session that downloads. */
  readonly requests: string;
  /** The file for the result. */
  readonly result: string;
}

export interface Result {
  /** The process ids of VS Code, and of the server that runs at the end. */
  readonly editor: number;
  readonly server?: number;
  readonly tests: { name: string; error?: string }[];
}

const task: Task = JSON.parse(readFileSync(process.env["FERROCUP_EDITOR_TASK"] ?? "", "utf8"));
const tests: { name: string; error?: string }[] = [];

async function test(name: string, body: () => Promise<void>): Promise<void> {
  try {
    await vscode.commands.executeCommand("notifications.clearAll");
    await body();
    tests.push({ name });
  } catch (error) {
    tests.push({
      name,
      error: error instanceof Error ? (error.stack ?? error.message) : `${error}`,
    });
  }
}

/** Waits until `get` gives something, and fails after some seconds. */
async function until<T>(
  what: string,
  get: () => T | undefined | Promise<T | undefined>,
  seconds = 20,
): Promise<T> {
  for (const end = Date.now() + seconds * 1000; ; await sleep(50)) {
    const value = await get();
    if (value !== undefined && value !== false) {
      return value;
    }
    assert.ok(Date.now() < end, `waited too long: ${what}\n${log()}`);
  }
}

/** The log of the extension. */
function log(): string {
  const files = globSync("logs/**/*Ferrocup.log", { cwd: task.user });
  const text = files.map((file) => readFileSync(path.join(task.user, file), "utf8")).join("");
  // VS Code ends the lines of a log as the system does.
  return text.replaceAll("\r\n", "\n");
}

/** The process id of each server that was started. */
const started = (): number[] =>
  [...log().matchAll(/Started ".*" lsp, process (\d+)/g)].map(([, pid]) => Number(pid));

/** Waits for a server that is not `before`, and that formats. */
async function newServer(before?: number): Promise<number> {
  return until("a new server", () => {
    const pid = started().at(-1);
    const isReady = log().split(`lsp, process ${pid}\n`)[1]?.includes("speaks protocol version");
    return pid !== undefined && pid !== before && isReady ? pid : undefined;
  });
}

/** What is shown, but for what VS Code says of the way it was started. */
async function shown(): Promise<string[]> {
  const all = await notifications(task.user);
  return all.filter((text) => !/extensions are temporarily disabled|as root user/.test(text));
}

/** After how many milliseconds without a notification the list of them is opened. */
const LIST_AFTER = 3000;

/**
 * Waits for what a notification gives. VS Code shows one that comes right after some others in the list of
 * notifications alone, so that is opened when nothing comes for a while. It closes once it is cleared, as
 * each test does at its start.
 */
function untilShown<T>(what: string, get: () => Promise<T | undefined>): Promise<T> {
  const start = Date.now();
  let isListOpen = false;
  return until(what, async () => {
    const value = await get();
    if (!value && !isListOpen && Date.now() - start > LIST_AFTER) {
      isListOpen = true;
      await vscode.commands.executeCommand("notifications.showList");
    }
    return value;
  });
}

/** VS Code may show a notification that comes right after some others in their list alone. */
const calm = (): Promise<void> => sleep(1000);

/** Whether a file is in front. On Windows VS Code writes the letter of a drive its own way. */
const isInFront = (file: string): boolean =>
  vscode.window.activeTextEditor?.document.fileName === vscode.Uri.file(file).fsPath;

const setPath = (value: string | undefined): Thenable<void> =>
  vscode.workspace
    .getConfiguration("ferrocup")
    .update("path", value, vscode.ConfigurationTarget.Global);

function write(name: string, text: string): string {
  const file = path.join(task.project, name);
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, text);
  return file;
}

const settings = (lines = "", version = task.version): string =>
  `ferrocup-version = "${version}"\njava-version = 27\n\n[formatter]\n${lines}`;

async function open(file: string): Promise<vscode.TextEditor> {
  return vscode.window.showTextDocument(await vscode.workspace.openTextDocument(file));
}

/** Opens a file whose text is not formatted, and waits until a server formats it. */
async function openServed(file: string): Promise<vscode.TextEditor> {
  const editor = await open(file);
  const { uri } = editor.document;
  await until(`a formatter for ${file}`, async () => {
    const edits = await vscode.commands.executeCommand<vscode.TextEdit[] | undefined>(
      "vscode.executeFormatDocumentProvider",
      uri,
      { tabSize: 4, insertSpaces: true },
    );
    return (edits ?? []).length > 0;
  });
  return editor;
}

const format = (): Thenable<unknown> =>
  vscode.commands.executeCommand("editor.action.formatDocument");
const formatSelection = (): Thenable<unknown> =>
  vscode.commands.executeCommand("editor.action.formatSelection");
const close = (): Thenable<unknown> =>
  vscode.commands.executeCommand("workbench.action.revertAndCloseActiveEditor");

/** Formats a file in the editor, saves it, and gives the bytes on disk. */
async function formatAndSave(file: string): Promise<string> {
  const { document } = await open(file);
  await format();
  // As a person saves. It writes the file even when the document did not change, which it may not have
  // when the file has more than one line ending: VS Code gave the document just one as it opened it.
  await vscode.commands.executeCommand("workbench.action.files.save");
  assert.ok(!document.isDirty, file);
  await close();
  return readFileSync(file, "utf8");
}

/** Formats copies with `ferr fmt` and these options, and gives the text of each. */
function formatWithFerr(
  files: readonly string[],
  folder: string,
  options: readonly string[] = [],
): string[] {
  const copies = files.map((file) => path.join(folder, path.relative(task.project, file)));
  for (const [index, file] of files.entries()) {
    const copy = copies[index] ?? "";
    mkdirSync(path.dirname(copy), { recursive: true });
    writeFileSync(copy, readFileSync(file));
    writeFileSync(
      path.join(path.dirname(copy), "ferrocup.toml"),
      readFileSync(path.join(path.dirname(file), "ferrocup.toml")),
    );
  }
  for (const copy of copies) {
    // 3 is for a file that is reported, such as one with a mistake, which is left as it is.
    const { status, stderr } = spawnSync(task.ferr, ["fmt", ...options, copy], {
      encoding: "utf8",
    });
    assert.ok(status === 0 || status === 3, `${copy}: ${status} ${stderr}`);
  }
  return copies.map((copy) => readFileSync(copy, "utf8"));
}

/** A folder for copies, outside the one that is open. */
const withFerr = (name: string): string => path.join(path.dirname(task.project), "with-ferr", name);

const ENDINGS = { lf: "\n", crlf: "\r\n", cr: "\r" } as const;
const withEnding = (text: string, ending: string): string => text.replace(/\r\n|\r|\n/g, ending);

/** Formats each file in the editor and with `ferr fmt`, and compares the bytes. */
async function compare(files: readonly string[], name: string): Promise<{ changed: number }> {
  assert.ok(files.length > 0, "there are files");
  const before = files.map((file) => readFileSync(file, "utf8"));
  const expected = formatWithFerr(files, withFerr(name));
  let changed = 0;
  for (const [index, file] of files.entries()) {
    assert.equal(await formatAndSave(file), expected[index], file);
    changed += before[index] === expected[index] ? 0 : 1;
  }
  return { changed };
}

async function main(): Promise<number> {
  const first = write("First.java", "class First {}\n");
  write("ferrocup.toml", settings());
  await test("without a path and without a key a person is told once, and no server starts", async () => {
    await open(first);
    await untilShown("the message", async () => (await shown()).length > 0);
    const texts = await shown();
    assert.equal(texts.length, 1, texts.join("\n"));
    assert.match(texts[0] ?? "", /^This build of the Ferrocup extension carries no key/);
    // VS Code shows a message once however often it is asked to while the message is there. So the
    // message is taken away, as a person does who has read it, and it must not come back.
    await vscode.commands.executeCommand("notifications.clearAll");
    await open(write("Second.java", "class Second {}\n"));
    await sleep(1000);
    assert.deepEqual(await shown(), []);
    // The workspace has a value of its own, which must not count.
    assert.deepEqual(started(), []);
  });

  await setPath(task.ferr);
  let server = await newServer();

  await test("every case of the formatter is saved as `ferr fmt` gives it", async () => {
    const files: string[] = [];
    for (const source of globSync("*/*.java", { cwd: task.cases })) {
      if (path.basename(source).split(".").length !== 2) {
        continue;
      }
      const text = readFileSync(path.join(task.cases, source), "utf8");
      const toml = readFileSync(
        path.join(task.cases, path.dirname(source), "ferrocup.toml"),
        "utf8",
      );
      for (const configured of ["lf", "crlf"] as const) {
        for (const own of ["lf", "crlf"] as const) {
          const folder = `${path.dirname(source)}/${path.basename(source, ".java")}-${own}-to-${configured}`;
          const lines = toml.split("\n").filter((line) => !line.startsWith("line-ending"));
          const table = lines.findIndex((line) => line === "[formatter]");
          const rest = table === -1 ? [...lines, "[formatter]"] : lines.slice(0, table + 1);
          const after = table === -1 ? [] : lines.slice(table + 1);
          const own_toml = [
            `ferrocup-version = "${task.version}"`,
            ...rest,
            `line-ending = "${configured}"`,
            ...after,
          ].join("\n");
          write(`cases/${folder}/ferrocup.toml`, own_toml);
          files.push(write(`cases/${folder}/Case.java`, withEnding(text, ENDINGS[own])));
        }
      }
    }
    assert.ok(files.length > 50, `${files.length} files`);
    const { changed } = await compare(files, "cases");
    assert.ok(changed > 30, `only ${changed} of ${files.length} files change`);
    assert.deepEqual(await shown(), []);
  });

  await test("mixed line endings, and lone carriage returns, are saved as `ferr fmt` gives them", async () => {
    const files: string[] = [];
    for (const configured of ["lf", "crlf"]) {
      for (const [name, text] of Object.entries({
        mixed: "class A {\n  int a;\r\n  int b;\r\n}\n",
        cr: "class A {\r  int a;\r}\r",
        all: "class A {\r  int a;\n  int b;\r\n}\n",
      })) {
        write(
          `mixed/${name}-${configured}/ferrocup.toml`,
          settings(`line-ending = "${configured}"\n`),
        );
        files.push(write(`mixed/${name}-${configured}/A.java`, text));
      }
    }
    await compare(files, "mixed");
  });

  await test("with `cr` a document keeps the line ending it has", async () => {
    for (const own of [ENDINGS.lf, ENDINGS.crlf]) {
      const name = own === ENDINGS.lf ? "lf" : "crlf";
      write(`cr-${name}/ferrocup.toml`, settings('line-ending = "cr"\n'));
      const text = "\n\nclass A {  \n  // a comment   \n}\n\n\n";
      const file = write(`cr-${name}/A.java`, withEnding(text, own));
      const [expected = ""] = formatWithFerr([file], withFerr("cr"));
      assert.equal(await formatAndSave(file), withEnding(expected, own));
    }
  });

  await test("a file is formatted on save", async () => {
    write("on-save/ferrocup.toml", settings('line-ending = "crlf"\n'));
    const file = write("on-save/A.java", "class A {\n}\n");
    const [expected] = formatWithFerr([file], withFerr("s"));
    const editor = vscode.workspace.getConfiguration("editor");
    await editor.update("formatOnSave", true, vscode.ConfigurationTarget.Global);
    try {
      const { document } = await open(file);
      const edit = new vscode.WorkspaceEdit();
      edit.insert(document.uri, new vscode.Position(0, 0), " ");
      edit.delete(document.uri, new vscode.Range(0, 0, 0, 0));
      await vscode.workspace.applyEdit(edit);
      const back = new vscode.WorkspaceEdit();
      back.delete(document.uri, new vscode.Range(0, 0, 0, 1));
      await vscode.workspace.applyEdit(back);
      assert.ok(document.isDirty);
      await document.save();
      assert.equal(readFileSync(file, "utf8"), expected);
    } finally {
      await editor.update("formatOnSave", undefined, vscode.ConfigurationTarget.Global);
      await close();
    }
  });

  await test("Format Selection saves what `ferr fmt` gives for the same lines", async () => {
    const lines = [
      "class  A  { // é😀",
      "    int  a ;",
      "    /* é😀 */ int  b ;  ",
      "    void  c( ) {",
      "        c( ) ;",
      "    }",
      "    int  d ;",
      "}",
      "",
    ];
    for (const [name, ending] of [
      ["lf", "\n"],
      ["crlf", "\r\n"],
    ] as const) {
      write(`selection-${name}/ferrocup.toml`, settings(`line-ending = "${name}"\n`));
      const text = lines.join(ending);
      for (const [first, last] of [
        [3, 3],
        [2, 4],
        [5, 7],
        [1, 9],
      ] as const) {
        // A file of its own each time: VS Code may still have the text of one that was just closed.
        const file = write(`selection-${name}/Lines${first}To${last}.java`, text);
        const options = ["--lines", `${first}:${last}`];
        const [expected] = formatWithFerr([file], withFerr("selection"), options);
        assert.notEqual(expected, text);
        const editor = await open(file);
        const end = editor.document.lineAt(last - 1).range.end;
        // From the end back to the start, as a person may select too.
        editor.selection = new vscode.Selection(end, new vscode.Position(first - 1, 0));
        await formatSelection();
        await editor.document.save();
        assert.equal(readFileSync(file, "utf8"), expected, `${name}, lines ${first} to ${last}`);
        await close();
      }
    }
    assert.deepEqual(await shown(), []);
  });

  await test("a selection keeps the line ending of the document", async () => {
    write("selection-other/ferrocup.toml", settings('line-ending = "crlf"\n'));
    const file = write("selection-other/A.java", "class A {\n int  a ;\n int  b ;\n}\n");
    const editor = await open(file);
    editor.selection = new vscode.Selection(1, 2, 1, 3);
    await formatSelection();
    await editor.document.save();
    assert.equal(readFileSync(file, "utf8"), "class A {\n  int a;\n int  b ;\n}\n");
    await close();
  });

  await test("several selections are formatted, also when two are in one statement", async () => {
    write("selections/ferrocup.toml", settings());
    const file = write(
      "selections/A.java",
      "class A {\n int  a  =  1 ;\n int  b ;\n int  c ;\n}\n",
    );
    const editor = await open(file);
    editor.selections = [
      new vscode.Selection(1, 1, 1, 4),
      new vscode.Selection(1, 9, 1, 13),
      new vscode.Selection(3, 1, 3, 4),
    ];
    await formatSelection();
    await editor.document.save();
    assert.equal(readFileSync(file, "utf8"), "class A {\n  int a = 1;\n int  b ;\n  int c;\n}\n");
    await close();
  });

  await test("a line ending that was changed by hand is set right again", async () => {
    write("by-hand/ferrocup.toml", settings('line-ending = "lf"\n'));
    const file = write("by-hand/A.java", "class A {\n}\n");
    const [expected] = formatWithFerr([file], withFerr("by-hand"));
    const editor = await open(file);
    await editor.edit((builder) => builder.setEndOfLine(vscode.EndOfLine.CRLF));
    assert.equal(editor.document.eol, vscode.EndOfLine.CRLF);
    await format();
    assert.equal(editor.document.eol, vscode.EndOfLine.LF);
    await editor.document.save();
    assert.equal(readFileSync(file, "utf8"), expected);
    await close();
  });

  await test("a file with a mistake is left as it is, and nothing is marked or shown", async () => {
    const text = "class A {\n  int = ;\n";
    const file = write("Mistake.java", text);
    assert.equal(await formatAndSave(file), text);
    const { document } = await open(file);
    // A mark would come some time after the file opened.
    await sleep(1000);
    assert.deepEqual(vscode.languages.getDiagnostics(document.uri), []);
    assert.deepEqual(await shown(), []);
    await until("the reason in the log", () => /Mistake\.java/.test(log()));
    await close();
  });

  await test("a mistake in `ferrocup.toml` shows as it is typed, and goes with it", async () => {
    const editor = await open(write("typed/ferrocup.toml", settings()));
    const { uri } = editor.document;
    const problems = (): vscode.Diagnostic[] => vscode.languages.getDiagnostics(uri);
    await editor.edit((builder) => builder.insert(new vscode.Position(0, 0), "jva = 1\n"));
    await until("the problem", () => problems().length > 0);
    assert.equal(problems()[0]?.source, "ferrocup");
    assert.ok(problems()[0]?.code);
    assert.equal(problems()[0]?.range.start.line, 0);
    await editor.edit((builder) => builder.delete(new vscode.Range(0, 0, 1, 0)));
    await until("no problem", () => problems().length === 0);
    await editor.edit((builder) => builder.insert(new vscode.Position(0, 0), "jva = 1\n"));
    await until("the problem again", () => problems().length > 0);
    await close();
    await until("no problem once it is closed", () => problems().length === 0);
  });

  await test("Restart Server gives a new process, once the old one has ended", async () => {
    const old = server;
    await open(first);
    await vscode.commands.executeCommand("ferrocup.restartServer");
    server = await newServer(old);
    assert.match(log(), new RegExp(`process ${old}, ended with exit code 0[^]*process ${server}`));
    assert.deepEqual(await shown(), []);
  });

  await test("a server that stops is started again, and formats, until it stopped five times", async () => {
    write("again/ferrocup.toml", settings('line-ending = "crlf"\n'));
    for (let stop = 1; stop < 5; stop += 1) {
      const old = server;
      process.kill(old, "SIGKILL");
      server = await newServer(old);
      const file = write(`again/A${stop}.java`, "class A {\n}\n");
      const [expected] = formatWithFerr([file], withFerr("again"));
      assert.equal(await formatAndSave(file), expected);
    }
    assert.deepEqual(await shown(), []);
    process.kill(server, "SIGKILL");
    await untilShown("the message", async () => (await shown()).length > 0);
    await sleep(1000);
    assert.match((await shown()).join("\n"), /^The Ferrocup server at ".*" keeps stopping.*$/);
    assert.equal(started().at(-1), server);
    assert.ok(await press(task.user, "Restart Server"));
    server = await newServer(server);
  });

  await test("Show Log opens the log", async () => {
    await vscode.commands.executeCommand("ferrocup.showLog");
    await until("the log", () =>
      vscode.window.visibleTextEditors.some(({ document }) => document.uri.scheme === "output"),
    );
    await vscode.commands.executeCommand("workbench.action.closePanel");
  });

  // The server in these is a script, and Windows runs no script as a program.
  if (process.platform === "win32") {
    tests.push({ name: "left out on Windows: what VS Code does when a server fails" });
  } else {
    server = await withFakeServer(server);
  }
  return server;
}

/** What VS Code does when a server fails in ways that `ferr` can't be made to. Gives the last server. */
async function withFakeServer(before: number): Promise<number> {
  let server = before;
  const folder = path.join(path.dirname(task.project), "fake");
  mkdirSync(folder);
  const fake = path.join(folder, "ferr");
  const plan = (value: object): void =>
    writeFileSync(path.join(folder, "plan.json"), JSON.stringify(value));
  writeFileSync(fake, fakeServer(task.node), { mode: 0o755 });

  await test("a server that ends while the client sets up is started again", async () => {
    await open(path.join(task.project, "First.java"));
    for (let round = 0; round < 3; round += 1) {
      writeFileSync(path.join(folder, "starts"), "");
      plan({ crashes: 1 });
      const old = server;
      await (round === 0
        ? setPath(fake)
        : vscode.commands.executeCommand("ferrocup.restartServer"));
      server = await until("the second start", async () => {
        const starts = readFileSync(path.join(folder, "starts"), "utf8").trim().split("\n");
        return starts.length === 2 ? Number(starts[1]) : undefined;
      });
      assert.equal(await newServer(old), server);
      assert.deepEqual(await shown(), []);
    }
  });

  await test("a request that failed changes nothing, and shows nothing", async () => {
    const file = write("Failing.java", "class A {\n}\n");
    const { document } = await open(file);
    for (const code of [-32801, -32800, -32803, -32603]) {
      plan({ error: code });
      const outcome = await Promise.resolve(format()).then(
        () => "done",
        (error: unknown) => `threw ${error}`,
      );
      await sleep(500);
      assert.equal(outcome, "done", `${code}`);
      assert.equal(document.getText(), "class A {\n}\n");
      assert.deepEqual(await shown(), [], `${code}`);
    }
    await until("the reason in the log", () => log().includes("the fake error -32603"));
    assert.ok(log().includes("the fake error -32803"));
    assert.doesNotMatch(log(), /the fake error -3280[01]/);
    await close();
  });

  await test("an error in the server's log shows nothing, and a message it asks for is shown", async () => {
    const { document } = await open(write("Failing.java", "class A {\n}\n"));
    plan({ log: "a fake log message", show: "a fake message" });
    await format();
    assert.ok(!document.isDirty);
    await untilShown("the message", async () => (await shown()).length > 0);
    await until("the log message", () => log().includes("a fake log message"));
    assert.deepEqual(await shown(), ["a fake message"]);
    await close();
  });

  await test("a server of another protocol version hears nothing of a document", async () => {
    plan({ version: 1000 });
    const old = server;
    await vscode.commands.executeCommand("ferrocup.restartServer");
    server = await until("the start", () => {
      const pid = started().at(-1);
      return pid !== old ? pid : undefined;
    });
    await until("its end", () => log().includes(`process ${server}, ended with exit code 0`));
    assert.deepEqual(readFileSync(path.join(folder, `heard-${server}`), "utf8").split("\n"), [
      "initialize",
      "initialized",
      "shutdown",
      "exit",
      "",
    ]);
  });

  await test("the number of workers is sent, and is left out when it is not set", async () => {
    await open(path.join(task.project, "First.java"));
    const setWorkers = (value: unknown): Thenable<void> =>
      vscode.workspace
        .getConfiguration("ferrocup")
        .update("workers", value, vscode.ConfigurationTarget.Global);
    const sent = (): string => readFileSync(path.join(folder, "options"), "utf8");
    plan({});
    for (const [value, options] of [
      [3, '{"workers":3}'],
      [undefined, "none"],
      [0, '{"workers":0}'],
    ] as const) {
      const old = server;
      await setWorkers(value);
      server = await newServer(old);
      assert.equal(sent(), options);
    }
    await setWorkers(1.5);
    await untilShown("the message", async () => (await shown()).length > 0);
    assert.match((await shown()).join("\n"), /^ferrocup\.workers must be a whole number.* 1\.5\.$/);
    await until("its end", () => log().includes(`process ${server}, ended`));
    assert.equal(started().at(-1), server);
    await setWorkers(undefined);
    server = await newServer(server);
  });

  await setPath(task.ferr);
  await open(path.join(task.project, "First.java"));
  return newServer(server);
}

async function other(): Promise<undefined> {
  await test("a server of another protocol version is told of once, and formats nothing", async () => {
    write("ferrocup.toml", settings('line-ending = "crlf"\n'));
    const file = write("A.java", "class A {\n}\n");
    await open(file);
    await untilShown("the message", async () => (await shown()).length > 0);
    await until("its end", () => /ended with exit code 0/.test(log()));
    assert.equal(await formatAndSave(file), "class A {\n}\n");
    await open(write("B.java", "class B {\n}\n"));
    await sleep(1000);
    // VS Code itself says that no formatter is there for the file.
    const texts = (await shown()).filter(
      (text) => /ferr/i.test(text) && !/no formatter/i.test(text),
    );
    assert.equal(texts.length, 1, texts.join("\n"));
    assert.match(texts[0] ?? "", /speaks version 1 of .* works with version 1000/);
    assert.equal(started().length, 1);
  });
}

/** Each project names the version that it runs, and the copies of two versions are installed. */
async function versions(): Promise<number> {
  const target = readdirSync(path.join(task.cache, "ferr", task.version))[0] ?? "";
  const own = (text: string): string => {
    const file = write("one/Expected.java", text);
    return formatWithFerr([file], withFerr("versions"))[0] ?? "";
  };
  const text = "class A {\n}\n\n\n";
  write("one/ferrocup.toml", settings());
  const expected = own(text);
  assert.notEqual(expected, text);

  await test("a file is formatted by the version that its project names", async () => {
    const file = write("one/A.java", text);
    await openServed(file);
    assert.equal(await formatAndSave(file), expected);
    assert.match(log(), new RegExp(`Started ".*${task.version}.*ferr(\\.exe)?" lsp`));
    assert.deepEqual(await shown(), []);
  });

  await test("a project with no version to read is told of once, and starts nothing", async () => {
    const before = started().length;
    write("none/ferrocup.toml", "java-version = 21\n");
    for (const name of ["A", "B"]) {
      const { document } = await open(write(`none/${name}.java`, text));
      await format();
      assert.equal(document.getText(), text);
    }
    const texts = (await shown()).filter((message) => /Ferrocup can't read/.test(message));
    assert.equal(texts.length, 1, texts.join("\n"));
    assert.match(texts[0] ?? "", /none.*ferrocup-version = "/);
    assert.equal(started().length, before);
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
  });

  // The other version is a script, and Windows runs no script as a program.
  if (process.platform === "win32") {
    tests.push({ name: "left out on Windows: two versions in one window" });
    await open(path.join(task.project, "one/A.java"));
    return newServer();
  }
  const copy = path.join(task.cache, "ferr", FAKE_VERSION, target);
  writeFileSync(path.join(copy, "plan.json"), JSON.stringify({ insert: "// fake\n" }));
  const heard = (): string[] =>
    globSync("heard-*", { cwd: copy }).flatMap((name) =>
      readFileSync(path.join(copy, name), "utf8").trim().split("\n"),
    );
  const isFake = (pid: number): boolean => existsSync(path.join(copy, `heard-${pid}`));
  // Characters that mean something in a pattern stand for themselves here.
  const folder = "two/a [b] {c,d}!";
  let fake = 0;

  await test("two versions run in one window, and each formats its own files alone", async () => {
    write("two/ferrocup.toml", settings("", FAKE_VERSION));
    const one = path.join(task.project, "one/A.java");
    writeFileSync(one, text);
    const two = write(`${folder}/A.java`, text);
    const three = write("two/B.java", text);
    await open(one);
    const real = started().at(-1);
    await openServed(two);
    fake = await newServer(real);
    assert.ok(isFake(fake));
    // Both servers run now, and the order of the files changes which one was used last.
    for (const [file, wanted] of [
      [one, expected],
      [two, `// fake\n${text}`],
      [three, `// fake\n${text}`],
    ] as const) {
      const { document } = await openServed(file);
      await format();
      assert.equal(document.getText(), wanted, file);
      await document.save();
    }
    assert.ok(!heard().some((line) => line.includes("/one/")), heard().join("\n"));
    assert.equal(heard().filter((line) => /didOpen.*two/.test(line)).length, 2);
    assert.deepEqual(await shown(), []);
    assert.equal(new Set(started()).size, 2);
  });

  await test("the open files move when a saved `ferrocup.toml` names another version", async () => {
    const { document } = await open(path.join(task.project, folder, "A.java"));
    write("two/ferrocup.toml", settings());
    // The system may take its time to say that a file changed on the disk.
    await until(
      "the end of the server that has no file left",
      () => log().includes(`process ${fake}, ended with exit code 0`),
      60,
    );
    assert.equal(heard().filter((line) => /didClose.*two/.test(line)).length, 2);
    await openServed(document.fileName);
    await format();
    assert.equal(document.getText(), own(`// fake\n${text}`));
    await document.save();
    // And back, saved in the editor, which starts a new one.
    const last = started().at(-1);
    const toml = await open(path.join(task.project, "two/ferrocup.toml"));
    const all = toml.document.validateRange(new vscode.Range(0, 0, 1000, 0));
    await toml.edit((builder) => builder.replace(all, settings("", FAKE_VERSION)));
    await sleep(500);
    assert.equal(started().at(-1), last, "text that is not saved does not count");
    await toml.document.save();
    fake = await newServer(last);
    assert.ok(isFake(fake));
    // The tab of the file may have closed, so its text is read afresh.
    const { document: again } = await openServed(document.fileName);
    await format();
    assert.match(again.getText(), /^\/\/ fake\n\/\/ fake\n/);
    await again.save();
  });

  await test("a file above the open folder is read again when a document opens", async () => {
    const above = path.join(path.dirname(task.project), "ferrocup.toml");
    writeFileSync(above, settings());
    const file = write("Above.java", text);
    await openServed(file);
    assert.equal(await formatAndSave(file), expected);
    await open(file);
    writeFileSync(above, settings("", FAKE_VERSION));
    await sleep(3000);
    const isSeen = log().split(`"${above}" names version ${FAKE_VERSION}`).length > 1;
    tests.push({ name: `a change above the open folder is ${isSeen ? "" : "not "}seen at once` });
    await open(write("Above2.java", text));
    await until("the new version", () =>
      log().includes(`"${above}" names version ${FAKE_VERSION}`),
    );
    const { document } = await openServed(path.join(task.project, "Above2.java"));
    await format();
    assert.match(document.getText(), /^\/\/ fake\n/);
    await vscode.commands.executeCommand("workbench.action.files.saveAll");
  });

  await test("a copy that was changed is not started, and is moved aside", async () => {
    appendFileSync(path.join(copy, "ferr"), "\n// changed\n");
    const before = started().length;
    // 0 would stand for every process of this run.
    assert.ok(fake > 0, "the fake server runs");
    process.kill(fake, "SIGKILL");
    await untilShown("the messages", async () => (await shown()).length === 2);
    const texts = (await shown()).join("\n");
    assert.match(texts, /^The installed copy of .* is not the one that was/m);
    assert.match(texts, /is not installed, and ferrocup\.download says never to download it/);
    assert.ok(!existsSync(copy));
    assert.equal(started().length, before);
    // The other version goes on.
    const one = path.join(task.project, "one/A.java");
    writeFileSync(one, text);
    await openServed(one);
    assert.equal(await formatAndSave(one), expected);
  });

  await test("no server was ever asked for a file that is not its own", async () => {
    assert.doesNotMatch(log(), /is not open/);
  });

  await vscode.commands.executeCommand("workbench.action.closeAllEditors");
  await open(path.join(task.project, "one/A.java"));
  await vscode.commands.executeCommand("ferrocup.restartServer");
  return newServer(started().at(-1));
}

/** The commands that run `ferr`, with the copy of the version that a project names. */
async function commands(): Promise<undefined> {
  write("one/ferrocup.toml", settings("indent-width = 4\n"));
  write("one/.gitignore", "/build/\n");
  const front = (): vscode.TextDocument | undefined => vscode.window.activeTextEditor?.document;
  const showSettings = (): Thenable<unknown> =>
    vscode.commands.executeCommand("ferrocup.showSettings");
  const config = (file: string): string =>
    spawnSync(task.ferr, ["config", file], {
      cwd: path.join(task.project, "one"),
      encoding: "utf8",
    }).stdout;

  await test("Show Settings shows what `ferr config` prints, in a tab that can't be edited", async () => {
    for (const name of ["one/src/A.java", "one/build/B.java", "one/.gitignore"]) {
      const file = name.endsWith("java") ? write(name, "class A {}\n") : write(name, "/build/\n");
      await open(file);
      await showSettings();
      const page = front();
      const expected = config(file);
      assert.match(expected, /^# path = "/);
      assert.equal(page?.getText().replaceAll("\r\n", "\n"), expected);
      assert.equal(
        page?.fileName.split(/[\\/]/).at(-1),
        `Settings for ${path.basename(file)}.toml`,
      );
      await vscode.commands.executeCommand("type", { text: "x" });
      assert.ok(!page?.isDirty);
      await close();
    }
    assert.match(config(path.join(task.project, "one/build/B.java")), /left-out = true/);
    assert.match(log(), new RegExp(`Started ".*${task.version}.*ferr(\\.exe)?" config `));
    assert.ok(
      !log().includes(`Started "${task.ferr}"`),
      "the workspace names it, which counts for nothing",
    );
    await vscode.commands.executeCommand("notifications.hideToasts");
  });

  await test("a page that is open gets the new settings, and unsaved ones are told of", async () => {
    const file = path.join(task.project, "one/src/A.java");
    const toml = await open(path.join(task.project, "one/ferrocup.toml"));
    const all = toml.document.validateRange(new vscode.Range(0, 0, 1000, 0));
    await open(file);
    await showSettings();
    const page = front();
    assert.match(page?.getText() ?? "", /^indent-width = 4$/m);
    const editor = await vscode.window.showTextDocument(toml.document);
    await editor.edit((builder) => builder.replace(all, settings("indent-width = 3\n")));
    const count = async (): Promise<number> =>
      (await shown()).filter((text) => /has changes that are not saved/.test(text)).length;
    await open(file);
    await showSettings();
    assert.match(page?.getText() ?? "", /^indent-width = 4$/m);
    await untilShown("the message", async () => (await count()) === 1);
    await toml.document.save();
    await vscode.commands.executeCommand("notifications.clearAll");
    await open(file);
    await showSettings();
    await until("the new text", () => /^indent-width = 3$/m.test(page?.getText() ?? ""));
    assert.equal(await count(), 0);
  });

  await test("a file with no settings, and one that is not on the disk, are told of", async () => {
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
    write("bad/ferrocup.toml", `${settings()}nonsense = 1\n`);
    await open(write("bad/A.java", "class A {}\n"));
    await calm();
    await showSettings();
    await untilShown("the message", async () =>
      (await shown()).some((text) => /^There are no settings to show for .*error: /.test(text)),
    );
    await vscode.window.showTextDocument(await vscode.workspace.openTextDocument({ content: "x" }));
    await calm();
    await showSettings();
    await untilShown("the other message", async () =>
      (await shown()).some((text) => /not a file on the disk/.test(text)),
    );
    await vscode.commands.executeCommand("workbench.action.revertAndCloseActiveEditor");
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
  });

  /** Waits for a notification. */
  const told = (what: RegExp): Promise<string> =>
    untilShown(`${what}`, async () => (await shown()).find((message) => what.test(message))).catch(
      async (error) => {
        throw new Error(
          `${what}, and shown is ${JSON.stringify(await shown())}\n${log().slice(-3000)}`,
          { cause: error },
        );
      },
    );
  const answer = async (button: string): Promise<void> => {
    const find = (): Promise<boolean> => press(task.user, button);
    // A run that is cancelled would be over by then.
    if (button !== "Cancel") {
      await sleep(1500);
    }
    await untilShown(`the button ${button}`, find);
  };
  /** Starts the command, after the time that a person who answers would take. */
  const formatProject = async (): Promise<{ readonly over: Thenable<unknown> }> => {
    await calm();
    const over = vscode.commands.executeCommand("ferrocup.formatProject");
    over.then(undefined, (error: unknown) =>
      tests.push({ name: "Format Project", error: `${error}` }),
    );
    return { over };
  };
  const read = (names: readonly string[]): string[] =>
    names.map((name) => readFileSync(path.join(task.project, name), "utf8"));

  await test("Format Project saves first, asks, and gives the bytes of `ferr fmt`", async () => {
    write("two/ferrocup.toml", settings('line-ending = "crlf"\n'));
    write("two/.gitignore", "/build/\n");
    write("two/other/ferrocup.toml", settings("", FAKE_VERSION));
    const texts = {
      "two/A.java": "class A{int a;}\n",
      "two/src/a [b] {c}/B.java": "class B{int é;}",
      "two/Done.java": "class Done {}\r\n",
      "two/Mistake.java": "class Mistake{\n",
      "two/build/Out.java": "class Out{}\n",
      "two/other/Other.java": "class Other{}\n",
    };
    const names = Object.keys(texts);
    for (const [name, text] of Object.entries(texts)) {
      write(name, text);
    }
    const { document, edit } = await open(path.join(task.project, "two/A.java"));
    const line = "// typed\n";
    await edit((builder) => builder.insert(new vscode.Position(0, 0), line));
    assert.ok(document.isDirty);
    const before = read(names);

    // Not saved: nothing happens.
    let run = await formatProject();
    await told(/^"A\.java" has unsaved changes/);
    await vscode.commands.executeCommand("notifications.clearAll");
    await run.over;
    assert.deepEqual(read(names), before);
    assert.ok(document.isDirty);

    // Saved, and answered with no: nothing but the file that was saved is written.
    run = await formatProject();
    await answer("Save All");
    const question = await told(/ would change\. Format them\?/);
    assert.match(question, /^2 files in ".*two" would change/);
    assert.match(question, /reported a problem with others/);
    await vscode.commands.executeCommand("notifications.clearAll");
    await run.over;
    const saved = [`${line}${texts["two/A.java"]}`, ...before.slice(1)];
    assert.deepEqual(read(names), saved);

    run = await formatProject();
    await answer("Format");
    await told(
      /^Not all of ".*two" was formatted, because Ferrocup reported a problem: 2 files written/,
    );
    await vscode.commands.executeCommand("notifications.clearAll");
    await run.over;
    const changed = names.slice(0, 2);
    // The files of the test for the other copy are what they were.
    for (const [index, name] of names.entries()) {
      if (!changed.includes(name)) {
        assert.equal(read([name])[0], before[index], name);
      }
    }
    const copies = changed.map((name, index) => {
      write(name.replace("two/", "copy/"), saved[index] ?? "");
      return path.join(task.project, name.replace("two/", "copy/"));
    });
    for (const copy of copies) {
      writeFileSync(
        path.join(path.dirname(copy), "ferrocup.toml"),
        readFileSync(path.join(task.project, "two/ferrocup.toml")),
      );
    }
    assert.deepEqual(read(changed), formatWithFerr(copies, withFerr("project")));
    // The open file has the new text, once VS Code has seen it.
    await until("the new text", () => document.getText() === read(changed)[0]);
    assert.ok(!document.isDirty);
    assert.match(log(), /Mistake\.java:/);
    assert.match(log(), /other.ferrocup\.toml/);
  });

  await test("Format Project says so when there is nothing to do", async () => {
    write("three/ferrocup.toml", settings());
    await open(write("three/A.java", "class A {}\n"));
    const run = await formatProject();
    await told(/^Nothing to format in ".*three": 0 files/);
    await vscode.commands.executeCommand("notifications.clearAll");
    await run.over;
  });

  await test("a file in two projects has a person pick one", async () => {
    write("outer/ferrocup.toml", settings());
    write("outer/in/ferrocup.toml", settings());
    const outer = write("outer/A.java", "class A{}\n");
    const inner = write("outer/in/B.java", "class B{}\n");
    await open(inner);
    const run = await formatProject();
    // The closest is the first, and a press of Enter takes it.
    await untilShown("the question", async () => {
      await sleep(300);
      await vscode.commands.executeCommand("workbench.action.acceptSelectedQuickOpenItem");
      return (await shown()).some((text) => /^1 file in ".*in" would change/.test(text));
    });
    await answer("Format");
    await told(/^Formatted ".*in": /);
    await vscode.commands.executeCommand("notifications.clearAll");
    await run.over;
    assert.equal(readFileSync(inner, "utf8"), "class B {}\n");
    assert.equal(readFileSync(outer, "utf8"), "class A{}\n");
  });

  if (process.platform === "win32") {
    tests.push({ name: "left out on Windows: cancelling a run that writes files" });
  } else {
    await test("cancelling a run that writes files leaves each file whole", async () => {
      write("many/ferrocup.toml", settings());
      const text = (index: number): string => `class C${index}{${"int a;".repeat(400)}}\n`;
      const count = 4000;
      for (let index = 0; index < count; index += 1) {
        write(`many/C${index}.java`, text(index));
      }
      await open(path.join(task.project, "many/C0.java"));
      const run = await formatProject();
      await answer("Format");
      await told(/^Formatting ".*many"/);
      // One that is cancelled before `ferr` starts writes nothing, and ends with no message.
      await until("the run", () => /Started ".*" fmt (?!--check).*many, process/.test(log()));
      await answer("Cancel");
      await told(/^Stopped before all of ".*many" was formatted: /);
      await vscode.commands.executeCommand("notifications.clearAll");
      await run.over;
      const formatted = `class C {\n${"  int a;\n".repeat(400)}}\n`;
      let written = 0;
      for (let index = 0; index < count; index += 1) {
        const now = readFileSync(path.join(task.project, `many/C${index}.java`), "utf8");
        if (now !== text(index)) {
          assert.equal(now, formatted.replace("class C ", `class C${index} `));
          written += 1;
        }
      }
      assert.ok(written < count, "it was stopped before its end");
    });
  }

  const accept = (): Thenable<unknown> =>
    vscode.commands.executeCommand("workbench.action.acceptSelectedQuickOpenItem");
  const created = path.join(task.project, "ferrocup.toml");
  /** Takes the first version of Java, once the list is there, and waits for the file. */
  const takeJava = async (): Promise<string> => {
    await until("the file", async () => {
      await sleep(300);
      await accept();
      return existsSync(created);
    });
    return readFileSync(created, "utf8");
  };
  const lines = `ferrocup-version = "${task.version}"\njava-version = 25\n`;

  await test("the message that no `ferrocup.toml` applies creates one, which works", async () => {
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
    const file = write("none/A.java", "class A{}\n");
    // The message comes as the file is opened.
    await calm();
    await open(file);
    await told(/^No ferrocup\.toml applies to the files in /);
    await answer("Create ferrocup.toml");
    assert.equal(await takeJava(), lines);
    await until("the file in front", () => isInFront(created));
    assert.match(config(created), /^java-version = 25$/m);
    // The extension sees the new file by itself.
    await openServed(file);
    await format();
    assert.equal(front()?.getText(), "class A {}\n");
    await close();
  });

  await test("Create ferrocup.toml never replaces one", async () => {
    writeFileSync(created, `${lines}# mine\n`);
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
    await vscode.commands.executeCommand("ferrocup.createConfig");
    assert.ok(isInFront(created), front()?.fileName);
    assert.equal(readFileSync(created, "utf8"), `${lines}# mine\n`);
  });

  await test("with a path set, the commands run that program and name its version", async () => {
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
    rmSync(created);
    await setPath(task.ferr);
    const run = vscode.commands.executeCommand("ferrocup.createConfig");
    assert.equal(await takeJava(), lines);
    await run;
    assert.ok(log().includes(`Started "${task.ferr}" --version`));
    await setPath(path.join(task.project, "no-ferr"));
    await vscode.commands.executeCommand("notifications.clearAll");
    await sleep(1000);
    // It was told of once when it was set, and is told of again to a person who asks for a run.
    await vscode.commands.executeCommand("ferrocup.showSettings");
    await told(/^ferrocup\.path is ".*no-ferr", and no file is there/);
    await setPath(undefined);
    // What is below it would be in two projects.
    rmSync(created);
  });

  if (process.platform === "win32") {
    tests.push({ name: "left out on Windows: a run that writes files as the window closes" });
  } else {
    // `run.ts` looks at what became of it.
    await test("a run that writes files goes on until the window closes", async () => {
      const script = write("closing/ferr", slowFerr(task.node));
      chmodSync(script, 0o755);
      write("closing/ferrocup.toml", settings());
      await open(write("closing/notes.txt", ""));
      await setPath(script);
      await formatProject();
      await answer("Format");
      await until("the run", () => existsSync(path.join(task.project, "closing/started")));
    });
  }

  return undefined;
}

async function downloads(): Promise<number> {
  const text = "class A {\n}\n\n\n";
  // VS Code itself may use the proxy too.
  const requests = (): string[] =>
    readFileSync(task.requests, "utf8")
      .split("\n")
      .filter((url) => url.includes("/releases/"));
  const copy = (version: string): string => path.join(task.cache, "ferr", version, task.target);
  const setting = (): vscode.WorkspaceConfiguration =>
    vscode.workspace.getConfiguration("ferrocup");
  const setDownload = (value: string | undefined): Thenable<void> =>
    setting().update("download", value, vscode.ConfigurationTarget.Global);
  const restart = async (): Promise<void> => {
    await calm();
    await vscode.commands.executeCommand("ferrocup.restartServer");
  };
  /** Waits for a notification. */
  const told = (what: RegExp): Promise<string> =>
    untilShown(`${what}`, async () => (await shown()).find((message) => what.test(message)));
  const answer = async (button: string): Promise<void> => {
    await calm();
    await untilShown(`the button ${button}`, () => press(task.user, button));
  };
  const offer = (version: string): RegExp =>
    new RegExp(`^Ferrocup ${version}, which the project names, is not installed\\. Download it`);
  /**
   * Makes the project name a version, and opens a file of it. There is one project, because VS Code
   * holds a file for a while after its tab was closed, and each version would still be needed.
   */
  const project = async (version: string): Promise<string> => {
    await calm();
    write("one/ferrocup.toml", settings("", version));
    const file = write(`one/For${version}.java`, text);
    await open(file);
    return file;
  };
  const own = task.version;
  const file = await project(own);

  await test("with a path nothing is asked for, and no installed copy is looked at", async () => {
    // A copy that is looked at is moved aside, because it has no signature.
    mkdirSync(copy(own), { recursive: true });
    writeFileSync(path.join(copy(own), "ferr"), "not a program");
    await openServed(file);
    await restart();
    await newServer(started().at(-1));
    assert.deepEqual(readdirSync(path.join(task.cache, "ferr")), [own]);
    assert.deepEqual(await shown(), []);
    assert.deepEqual(requests(), []);
    rmSync(task.cache, { recursive: true });
  });

  await test("the download is offered, again by Restart Server, and `Download` gets it", async () => {
    const before = started().length;
    await setPath(undefined);
    await told(offer(own));
    await vscode.commands.executeCommand("notifications.hideToasts");
    await until("no notification", async () => (await shown()).length === 0);
    await restart();
    await told(offer(own));
    // The older one gave way to it, which is no answer.
    assert.equal((await shown()).length, 1);
    assert.doesNotMatch(log(), /turned down/);
    // The settings of the workspace say `always`, and count for nothing.
    assert.equal(setting().inspect("download")?.globalValue, undefined);
    assert.deepEqual(requests(), []);
    assert.equal(started().length, before);

    await answer("Download");
    await until("a server", () => started().length > before);
    await openServed(file);
    assert.equal(
      await formatAndSave(file),
      formatWithFerr([write("one/Own.java", text)], withFerr("own"))[0],
    );
    const address = `http://releases.ferrocup.test/releases/v${own}/ferr-${task.target}`;
    const exe = process.platform === "win32" ? ".exe" : "";
    assert.deepEqual(requests().sort(), [`${address}${exe}`, `${address}.sig`].sort());
    assert.deepEqual(readdirSync(copy(own)).sort(), [`ferr${exe}`, "ferr.sig"]);
    assert.ok(log().includes(`Started "${path.join(copy(own), `ferr${exe}`)}" lsp`));
    assert.equal(setting().inspect("download")?.globalValue, undefined);
  });

  await test("a version that is installed is not asked for again", async () => {
    const [before, asked] = [started().at(-1), requests().length];
    await open(file);
    await restart();
    await newServer(before);
    assert.equal(requests().length, asked);
    // What said that it was downloading is gone.
    await until("no notification", async () => (await shown()).length === 0);
  });

  await test("`Not Now` downloads nothing, and holds", async () => {
    const asked = requests().length;
    await project("2.0.0");
    await told(offer("2.0.0"));
    await answer("Not Now");
    await until("no notification", async () => (await shown()).length === 0);
    await open(write("one/B.java", text));
    await restart();
    await told(/^Ferrocup 2\.0\.0, .* Its download was turned down/);
    assert.equal(requests().length, asked);
  });

  await test("a release that does not exist is told of, and is offered again", async () => {
    await project("3.0.0");
    await told(offer("3.0.0"));
    await answer("Download");
    await told(/^Ferrocup 3\.0\.0 could not be downloaded: .*404/);
    assert.ok(!existsSync(copy("3.0.0")));
    await answer("Restart Server");
    await told(offer("3.0.0"));
    await answer("Not Now");
  });

  await test("what is not the release is never installed or started", async () => {
    const before = started().length;
    await project(RELEASED.swapped);
    await told(offer(RELEASED.swapped));
    await answer("Download");
    await told(new RegExp(`^What was downloaded as Ferrocup ${RELEASED.swapped} is not a release`));
    assert.ok(!existsSync(path.dirname(copy(RELEASED.swapped))));
    assert.equal(started().length, before);
  });

  await test("a server that failed starts once a command has got its version", async () => {
    await project(RELEASED.late);
    await told(offer(RELEASED.late));
    await answer("Download");
    await told(new RegExp(`^Ferrocup ${RELEASED.late} could not be downloaded: .*404`));
    await vscode.commands.executeCommand("notifications.clearAll");
    const before = started().length;
    await calm();
    const run = vscode.commands.executeCommand("ferrocup.showSettings");
    await told(offer(RELEASED.late));
    await answer("Download");
    await run;
    assert.ok(log().includes(`Started "${path.join(copy(RELEASED.late), "ferr")}`));
    await until("a server", () => started().length > before);
  });

  await test("a command has a version downloaded that no server needs", async () => {
    const before = started().length;
    await calm();
    write("two/ferrocup.toml", settings("", RELEASED.command));
    await open(write("two/notes.txt", ""));
    const run = vscode.commands.executeCommand("ferrocup.showSettings");
    await told(offer(RELEASED.command));
    await answer("Download");
    await run;
    // This is another version under that number, and it refuses the project, in its own words.
    await told(/^There are no settings to show for ".*notes\.txt": .*ferrocup-version/);
    assert.equal(started().length, before);
    await close();
  });

  await test("with `never` nothing is downloaded, and the other way is named", async () => {
    const asked = requests().length;
    await setDownload("never");
    await project(RELEASED.other);
    const never = "ferrocup\\.download says never to download it\\. Set ferrocup\\.path";
    await told(new RegExp(`^Ferrocup ${RELEASED.other}, .*${never}`));
    await sleep(1000);
    assert.equal(requests().length, asked);
  });

  await test("`Always Download` sets the setting, and gets the version", async () => {
    const before = started().length;
    await setDownload(undefined);
    await told(offer(RELEASED.other));
    await answer("Always Download");
    await until("a server", () => started().length > before);
    assert.equal(setting().inspect("download")?.globalValue, "always");
    assert.ok(existsSync(copy(RELEASED.other)));
  });

  await test("with `always` nothing is asked", async () => {
    const asked = requests().length;
    await project("4.0.0");
    await told(/^Ferrocup 4\.0\.0 could not be downloaded: .*404/);
    assert.ok(requests().length > asked);
    const offered = "Version 4.0.0 is not installed, and its download is offered";
    assert.ok(!log().includes(offered));
    // One that failed is offered all the same, and is not tried again by itself.
    const count = (): number => requests().filter((url) => url.includes("/v4.0.0/")).length;
    const tried = count();
    await restart();
    await told(offer("4.0.0"));
    assert.equal(count(), tried);
  });

  await test("the log has no error for a copy that is not there yet", async () => {
    assert.match(log(), /\[info\] Downloading version /);
    assert.doesNotMatch(log(), /no copy to start/);
  });

  const last = started().at(-1);
  await project(own);
  return newServer(last);
}

async function killed(): Promise<number> {
  let server = 0;
  await test("a server starts for an open file", async () => {
    write("ferrocup.toml", settings());
    await open(write("A.java", "class A {\n}\n"));
    server = await newServer();
  });
  return server;
}

/** VS Code calls this. */
export async function run(): Promise<void> {
  let server: number | undefined;
  try {
    const session = { main, other, versions, commands, downloads, killed }[task.session];
    assert.ok(session);
    server = await session();
  } catch (error) {
    tests.push({
      name: "the session",
      error: error instanceof Error ? `${error.stack}` : `${error}`,
    });
  }
  const editor = Number(process.env["VSCODE_PID"]);
  const result: Result = { editor, ...(server !== undefined && { server }), tests };
  // `run.ts` reads it as soon as it is there.
  writeFileSync(`${task.result}.new`, JSON.stringify(result));
  renameSync(`${task.result}.new`, task.result);
  if (task.session === "killed") {
    // VS Code closes the window when this is done, and here it must not get that far.
    await sleep(60_000);
  }
}
