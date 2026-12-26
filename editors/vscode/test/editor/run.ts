// Runs the extension in a real VS Code, as `just test-in-editor` does. `tests.ts` has what runs inside
// it. VS Code is fetched at the version that the manifest names, and gets a folder of its own for its
// data and its extensions, so the VS Code of whoever runs this is never touched.

import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import {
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
import { tmpdir } from "node:os";
import * as path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

import { downloadAndUnzipVSCode } from "@vscode/test-electron";
import { type Plugin, rolldown } from "rolldown";

import manifest from "../../package.json" with { type: "json" };
import config from "../../rolldown.config.ts";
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

/** Makes a build of the extension that works with another protocol version than the server's. */
async function buildOther(folder: string): Promise<void> {
  const source = path.join(extension, "src", "protocol.ts");
  let changed = false;
  await bundle(
    path.join(extension, "src", "extension.ts"),
    path.join(folder, "dist", "extension.cjs"),
    [
      {
        name: "ferrocup-other-protocol",
        transform(code, id) {
          if (path.relative(id, source) !== "") {
            return null;
          }
          const other = code.replace(/(PROTOCOL_VERSIONS[^=]*= )\[[^\]]*\]/, "$1[1000]");
          changed = other !== code;
          return { code: other };
        },
      },
    ],
  );
  assert.ok(changed, "the build has another protocol version");
  cpSync(path.join(extension, "package.json"), path.join(folder, "package.json"));
}

interface Session {
  readonly name: string;
  /** The folder of the extension. */
  readonly extension: string;
  readonly settings: object;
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
  // A workspace's value, which must never be used.
  const own = JSON.stringify({ "ferrocup.path": ferr });
  writeFileSync(path.join(project, ".vscode", "settings.json"), own);
  const task: Task = {
    session: session.name,
    ferr,
    node: process.execPath,
    user,
    project,
    cases: path.join(repository, "crates", "ferrocup_java_format", "tests", "cases"),
    version: manifest.version,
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

async function runSession(code: string, tests: string, session: Session): Promise<void> {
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
  await runSession(code, tests, { name: "main", extension, settings: {} });
  await runSession(code, tests, { name: "other", extension: other, settings: withPath });
  await runSession(code, tests, { name: "killed", extension, settings: withPath });
} finally {
  if (process.env["FERROCUP_EDITOR_KEEP"] === undefined) {
    // A helper of VS Code may hold a file for a moment on Windows.
    rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  } else {
    console.log(root);
  }
}
if (failed > 0) {
  console.log(`\n${failed} failed`);
  process.exit(1);
}
