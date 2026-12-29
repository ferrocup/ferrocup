// Runs the extension in a real VS Code, as `just test-in-editor` does. `tests.ts` has what runs inside
// it. VS Code is fetched at the version that the manifest names, and gets a folder of its own for its
// data and its extensions, so the VS Code of whoever runs this is never touched.

import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import {
  appendFileSync,
  closeSync,
  cpSync,
  existsSync,
  globSync,
  mkdirSync,
  mkdtempSync,
  openSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

import { downloadAndUnzipVSCode } from "@vscode/test-electron";
import { type Plugin, rolldown } from "rolldown";

import manifest from "../../package.json" with { type: "json" };
import config from "../../rolldown.config.ts";
import { binaryName, signatureName } from "../../src/download.ts";
import { copyFolder, fileNames } from "../../src/install.ts";
import type { Target } from "../../src/signature.ts";
import { readReport, targetFor } from "../../src/target.ts";
import { keyPair, signed } from "../release.ts";
import { FAKE_VERSION, fakeServer } from "./fake-server.ts";
import { RELEASED } from "./releases.ts";
import type { Result, Task } from "./tests.ts";

/** How long one VS Code may take, in milliseconds. */
const LIMIT = 6 * 60 * 1000;

const extension = path.join(import.meta.dirname, "..", "..");
const repository = path.join(extension, "..", "..");
const [ferrArgument] = process.argv.slice(2);
if (ferrArgument === undefined) {
  throw new Error("give the path of the ferr to test with");
}
const ferr = path.resolve(ferrArgument);
assert.ok(existsSync(ferr), `${ferr} is there`);

// Its real path, as VS Code writes it: on Windows, with no short names in it. It is short itself,
// because VS Code puts a socket there, and macOS limits the length of a socket's path.
const root = mkdtempSync(path.join(realpathSync.native(tmpdir()), "ferr-"));

/** Bundles a file of this package into one that VS Code can load. */
async function bundle(input: string, file: string, plugins: Plugin[] = []): Promise<void> {
  const { platform, external, transform } = config as {
    platform: "node";
    external: string[];
    transform: { target: string };
  };
  const build = await rolldown({ input, platform, external, transform, plugins });
  await build.write({ file, format: "cjs" });
  await build.close();
}

/** Makes a build of the extension that has another text for some of the files in `src`. */
async function buildWith(folder: string, files: Readonly<Record<string, string>>): Promise<void> {
  const left = new Set(Object.keys(files));
  await bundle(
    path.join(extension, "src", "extension.ts"),
    path.join(folder, "dist", "extension.cjs"),
    [
      {
        name: "ferrocup-other-files",
        load(id) {
          const name = path.relative(path.join(extension, "src"), id);
          left.delete(name);
          return files[name] ?? null;
        },
      },
    ],
  );
  assert.deepEqual([...left], [], "the build has every file that was replaced");
  cpSync(path.join(extension, "package.json"), path.join(folder, "package.json"));
}

/** What the session with installed copies starts with. */
interface Installed {
  /** The folder of a build that takes copies from `cache`, checked with a key that is made here. */
  readonly extension: string;
  readonly cache: string;
}

/** The build for this machine. The extension has to find the same one inside VS Code. */
function ownTarget(): Target {
  const { platform, arch } = process;
  const target = targetFor({ platform, arch, report: () => readReport(process.report) });
  assert.ok(target, "this machine has a target");
  return target;
}

/** Installs the `ferr` that is tested, and a fake one as another version. */
async function installCopies(name: string, files = {}): Promise<Installed> {
  const pair = keyPair();
  const folder = path.join(root, name);
  // Not in that folder: its package.json would have Node read a script there as a module.
  const cache = path.join(root, `${name}-cache`);
  await buildWith(folder, {
    "keys.ts": `export const RELEASE_KEYS = ${JSON.stringify([pair.pem])};`,
    "cache.ts": `export const cacheDirectory = () => ${JSON.stringify(cache)};`,
    // Nothing here is downloaded, and it could not be.
    "address.ts": `export const RELEASES = "http://releases.ferrocup.test";
      export const isAllowed = () => false;`,
    ...files,
  });
  const target = ownTarget();
  // Windows runs no script as a program.
  const copies = { [manifest.version]: readFileSync(ferr) };
  if (process.platform !== "win32") {
    copies[FAKE_VERSION] = Buffer.from(fakeServer(process.execPath));
  }
  for (const [version, binary] of Object.entries(copies)) {
    const at = copyFolder(cache, version, target);
    const names = fileNames(target);
    mkdirSync(at, { recursive: true });
    writeFileSync(path.join(at, names.binary), binary, { mode: 0o755 });
    writeFileSync(path.join(at, names.signature), signed(pair, version, target, binary));
  }
  return { extension: folder, cache };
}

/** What the session that downloads starts with. */
interface Downloading extends Installed {
  /** The file that has a line for each request. */
  readonly requests: string;
  /** The proxy that its VS Code uses. */
  readonly proxy: string;
  close(): void;
}

/**
 * Makes a build of the extension that downloads from a host that does not exist, and starts a proxy on
 * this machine that answers for that host. So a download works only through the editor's proxy.
 */
async function serveReleases(): Promise<Downloading> {
  const pair = keyPair();
  const folder = path.join(root, "downloading");
  // Its folder is made with the first copy.
  const cache = path.join(folder, "cache");
  const requests = path.join(folder, "requests.txt");
  const origin = "http://releases.ferrocup.test";
  await buildWith(folder, {
    "keys.ts": `export const RELEASE_KEYS = ${JSON.stringify([pair.pem])};`,
    "cache.ts": `export const cacheDirectory = () => ${JSON.stringify(cache)};`,
    "address.ts": `export const RELEASES = "${origin}/releases";
      export const isAllowed = (address: URL) => address.origin === "${origin}";`,
  });
  writeFileSync(requests, "");
  const target = ownTarget();
  const real = readFileSync(ferr);
  const files = new Map<string, Buffer>();
  const put = (version: string, binary: Buffer, name = version): void => {
    files.set(`/releases/v${version}/${binaryName(target)}`, binary);
    files.set(`/releases/v${version}/${signatureName(target)}`, signed(pair, name, target, binary));
  };
  put(manifest.version, real);
  put(RELEASED.other, real);
  // A release under another one's number.
  put(RELEASED.swapped, real, manifest.version);
  // One that is not there when it is first asked for, and one that only a command asks for.
  put(RELEASED.late, real);
  put(RELEASED.command, real);
  const asked = new Set<string>();
  const server = createServer(({ url = "" }, response) => {
    // A proxy is asked for a whole address.
    appendFileSync(requests, `${url}\n`);
    const { origin: host, pathname } = new URL(url, "http://not-a-proxy.test");
    const isEarly = pathname.includes(`/v${RELEASED.late}/`) && !asked.has(pathname);
    asked.add(pathname);
    const file = host === origin && !isEarly ? files.get(pathname) : undefined;
    response.writeHead(file === undefined ? 404 : 200).end(file);
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const proxy = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  const close = (): void => {
    server.closeAllConnections();
    server.close();
  };
  return { extension: folder, cache, requests, proxy, close };
}

/** Makes a build of the extension that works with another protocol version than the server's. */
async function buildOther(folder: string): Promise<void> {
  const source = readFileSync(path.join(extension, "src", "protocol.ts"), "utf8");
  const other = source.replace(/(PROTOCOL_VERSIONS[^=]*= )\[[^\]]*\]/, "$1[1000]");
  assert.notEqual(other, source, "the build has another protocol version");
  await buildWith(folder, { "protocol.ts": other });
}

interface Session {
  readonly name: string;
  /** The folder of the extension. */
  readonly extension: string;
  readonly settings: object;
  /** The cache directory of a session with installed copies. */
  readonly cache?: string;
  /** The file with the requests of a session that downloads. */
  readonly requests?: string;
}

interface Running {
  readonly task: Task;
  /** What VS Code printed, in a file. */
  readonly printed: string;
  /** The process id of what was started. */
  readonly pid: number | undefined;
  /** Done when VS Code has ended. */
  readonly ended: Promise<unknown>;
}

/** Starts a VS Code that runs the tests of one session. */
function start(code: string, tests: string, session: Session): Running {
  const home = path.join(root, session.name);
  const user = path.join(home, "user");
  const project = path.join(home, "project");
  mkdirSync(path.join(user, "User"), { recursive: true });
  mkdirSync(path.join(project, ".vscode"), { recursive: true });
  // Nothing here signs in, updates, reports or asks.
  const settings = {
    "chat.disableAIFeatures": true,
    "editor.formatOnSave": false,
    "extensions.autoCheckUpdates": false,
    "extensions.autoUpdate": false,
    "extensions.ignoreRecommendations": true,
    "files.autoSave": "off",
    "git.enabled": false,
    "telemetry.telemetryLevel": "off",
    "update.mode": "none",
    "workbench.startupEditor": "none",
    "[java]": { "editor.defaultFormatter": `${manifest.publisher}.${manifest.name}` },
    ...session.settings,
  };
  writeFileSync(path.join(user, "User", "settings.json"), JSON.stringify(settings));
  // A workspace's values, which must never be used. The one for downloads is only for a build that does
  // not have the real address.
  const own = JSON.stringify({
    "ferrocup.path": ferr,
    ...(session.cache !== undefined && { "ferrocup.download": "always" }),
  });
  writeFileSync(path.join(project, ".vscode", "settings.json"), own);
  const task: Task = {
    session: session.name,
    ferr,
    node: process.execPath,
    user,
    project,
    cases: path.join(repository, "crates", "ferrocup_java_format", "tests", "cases"),
    version: manifest.version,
    cache: session.cache ?? "",
    requests: session.requests ?? "",
    target: ownTarget(),
    result: path.join(home, "result.json"),
  };
  const taskFile = path.join(home, "task.json");
  writeFileSync(taskFile, JSON.stringify(task));
  const args = [
    project,
    `--user-data-dir=${user}`,
    `--extensions-dir=${path.join(home, "extensions")}`,
    `--extensionDevelopmentPath=${session.extension}`,
    `--extensionTestsPath=${tests}`,
    "--disable-extensions",
    "--disable-workspace-trust",
    "--disable-telemetry",
    "--disable-updates",
    "--disable-crash-reporter",
    "--skip-welcome",
    "--skip-release-notes",
    "--no-cached-data",
    "--disable-gpu",
    // The keys and passwords of whoever runs this are never asked for.
    "--use-mock-keychain",
    "--password-store=basic",
    // The tests read what the window shows through this. The port is on this machine only.
    "--remote-debugging-port=0",
    // The window may be behind others, or hidden.
    "--disable-renderer-backgrounding",
    "--disable-background-timer-throttling",
    "--disable-backgrounding-occluded-windows",
    // A container has no way to set up the sandbox.
    ...(process.platform === "linux" ? ["--no-sandbox"] : []),
  ];
  const printed = path.join(home, "printed.txt");
  const output = openSync(printed, "w");
  const ownHome = path.join(home, "home");
  mkdirSync(ownHome);
  // VS Code also keeps files in the home folder, whatever the folders above are, and reads its
  // `argv.json` from there. So it gets another home, and another folder for temporary files.
  const env: NodeJS.ProcessEnv = {
    ...process.env,
    HOME: ownHome,
    USERPROFILE: ownHome,
    APPDATA: path.join(ownHome, "AppData", "Roaming"),
    LOCALAPPDATA: path.join(ownHome, "AppData", "Local"),
    XDG_CONFIG_HOME: path.join(ownHome, ".config"),
    XDG_CACHE_HOME: path.join(ownHome, ".cache"),
    XDG_DATA_HOME: path.join(ownHome, ".local", "share"),
    XDG_STATE_HOME: path.join(ownHome, ".local", "state"),
    TMPDIR: root,
    TMP: root,
    TEMP: root,
    FERROCUP_EDITOR_TASK: taskFile,
  };
  // Set in a terminal of VS Code. It would make this one run as plain Node.
  delete env["ELECTRON_RUN_AS_NODE"];
  const editor = spawn(code, args, {
    env,
    stdio: ["ignore", output, output],
  });
  closeSync(output);
  const ended = new Promise((resolve) => editor.once("exit", resolve));
  return { task, printed, ended, pid: editor.pid };
}

/** Whether a process is running. */
function isRunning(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

/** Waits until `isTrue` is, and fails after 20 seconds. */
async function until(what: string, isTrue: () => boolean): Promise<void> {
  for (const end = Date.now() + 20_000; !isTrue(); await sleep(50)) {
    assert.ok(Date.now() < end, `waited too long: ${what}`);
  }
}

/** What the tests inside VS Code wrote, once they did. */
function resultOf({ task }: Running): Result | undefined {
  return existsSync(task.result) ? JSON.parse(readFileSync(task.result, "utf8")) : undefined;
}

/** Ends a VS Code that this run started, by the process id that it gave. */
function kill(pid: number): void {
  if (process.platform === "win32") {
    // The main process alone, as the system's own tool ends one.
    execFileSync("taskkill", ["/F", "/PID", String(pid)]);
  } else {
    process.kill(pid, "SIGKILL");
  }
}

/** The log of the extension. */
function logOf({ task }: Running): string {
  const files = globSync("logs/**/*Ferrocup.log", { cwd: task.user });
  return files.map((file) => readFileSync(path.join(task.user, file), "utf8")).join("");
}

let failed = 0;
let ran = 0;
/** The one session to run, to try a change on. */
const only = process.env["FERROCUP_EDITOR_SESSION"];

async function runSession(code: string, tests: string, session: Session): Promise<void> {
  if (only !== undefined && only !== session.name) {
    return;
  }
  ran += 1;
  console.log(`\n${session.name}`);
  const running = start(code, tests, session);
  try {
    const timer = new AbortController();
    await Promise.race([
      running.ended,
      sleep(LIMIT, undefined, { signal: timer.signal }),
      (async () => {
        while (resultOf(running) === undefined || session.name !== "killed") {
          await sleep(100, undefined, { signal: timer.signal });
        }
      })(),
    ]).finally(() => timer.abort());
    const result = resultOf(running);
    assert.ok(result, `the tests wrote no result:\n${readFileSync(running.printed, "utf8")}`);
    for (const { name, error } of result.tests) {
      console.log(error === undefined ? `  ok    ${name}` : `  FAIL  ${name}\n${error}`);
      failed += error === undefined ? 0 : 1;
    }
    assert.ok(result.tests.length > 0, "the session ran no test");
    if (session.name === "killed") {
      const { server, editor } = result;
      assert.ok(server !== undefined && isRunning(server), "the server runs");
      kill(editor);
      await until("the editor ends", () => !isRunning(editor));
      await until("the server ends once its editor is gone", () => !isRunning(server));
      console.log("  ok    the server ends by itself when VS Code is killed");
    } else if (session.name === "commands" && process.platform !== "win32") {
      const interrupted = path.join(running.task.project, "closing", "interrupted");
      await until("the run is asked to stop with the window", () => existsSync(interrupted));
      console.log("  ok    a run that writes files is asked to stop when the window closes");
    } else if (result.server !== undefined) {
      const { server } = result;
      await until("the server ends with the window", () => !isRunning(server));
      assert.match(logOf(running), new RegExp(`process ${server}, ended with exit code 0`));
      console.log("  ok    the server ends with exit code 0 when the window closes");
    }
  } catch (error) {
    failed += 1;
    console.log(`  FAIL  ${error instanceof Error ? error.message : error}`);
  } finally {
    const result = resultOf(running);
    for (const pid of new Set([running.pid, result?.editor, result?.server])) {
      if (pid !== undefined && isRunning(pid)) {
        kill(pid);
        await until("a process that was left ends", () => !isRunning(pid));
      }
    }
    if (process.env["FERROCUP_EDITOR_LOG"] !== undefined) {
      console.log(logOf(running));
    }
  }
}

try {
  const code = await downloadAndUnzipVSCode({
    version: manifest.engines.vscode.replace("^", ""),
    cachePath: path.join(repository, "target", "vscode"),
  });
  const tests = path.join(root, "tests.cjs");
  await bundle(path.join(import.meta.dirname, "tests.ts"), tests);
  const other = path.join(root, "other");
  await buildOther(other);
  const withPath = { "ferrocup.path": ferr };
  // It starts with no path, and tests what a person is told then. With the real keys that is an offer to
  // download a release from GitHub, which the session "downloads" tests with a host of its own.
  const keyless = path.join(root, "keyless");
  await buildWith(keyless, { "keys.ts": "export const RELEASE_KEYS = [];" });
  await runSession(code, tests, { name: "main", extension: keyless, settings: {} });
  await runSession(code, tests, { name: "other", extension: other, settings: withPath });
  const installed = await installCopies("with-copies");
  // Nothing here may use the network, also not when a copy is gone.
  const never = { "ferrocup.download": "never" };
  await runSession(code, tests, { name: "versions", ...installed, settings: never });
  // VS Code shows no dialog in a test, so the question comes in a notification.
  const commands = await installCopies("for-commands", {
    "question.ts": `import * as vscode from "vscode";
      export const ask = async ({ text, detail, button }) =>
        (await vscode.window.showWarningMessage(text + " " + detail, button)) === button;`,
  });
  await runSession(code, tests, { name: "commands", ...commands, settings: never });
  const { proxy, close, ...downloading } = await serveReleases();
  // The extension has to ask for this one, also when it runs in the editor on Linux.
  console.log(`\nThe build for this machine is ${ownTarget()}`);
  try {
    const settings = { ...withPath, "http.proxy": proxy };
    await runSession(code, tests, { name: "downloads", ...downloading, settings });
  } finally {
    close();
  }
  await runSession(code, tests, { name: "killed", extension, settings: withPath });
} finally {
  if (process.env["FERROCUP_EDITOR_KEEP"] === undefined) {
    // A helper of VS Code may hold a file for a moment on Windows.
    rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  } else {
    console.log(root);
  }
}
assert.ok(ran > 0, `there is no session named ${only}`);
if (failed > 0) {
  console.log(`\n${failed} failed`);
  process.exit(1);
}
