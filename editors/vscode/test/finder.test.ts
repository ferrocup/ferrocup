import assert from "node:assert/strict";
import { test } from "node:test";

import type { Found, Inspected } from "../src/binary.ts";
import { type Editor, Finder } from "../src/finder.ts";
import type { Button } from "../src/messages.ts";
import { Notices } from "../src/notices.ts";

/** An editor that keeps what it was asked to do, and a disk whose answers wait for `answer`. */
function session() {
  const story: string[] = [];
  const looks: { path: string | undefined; answer: (found: Found) => void }[] = [];
  const state: {
    settings: Inspected;
    workers?: unknown;
    button: Button | undefined;
  } = {
    settings: {},
    button: undefined,
  };
  const editor: Editor = {
    platform: "linux",
    settings: () => ({
      inspect: (name) =>
        ({ path: state.settings, workers: { globalValue: state.workers, workspaceValue: 7 } })[
          name
        ],
      // What VS Code merges from every place. Nothing may ask for it.
      get: () => assert.fail("only `inspect` tells whose value it is"),
    }),
    wait: () => {},
    use: (program) =>
      void story.push(program === undefined ? "use: " : `use: ${JSON.stringify(program)}`),
    info: (text) => void story.push(`info: ${text}`),
    error: (text) => void story.push(`error: ${text}`),
  };
  const notices = new Notices({
    show: async ({ text }) => {
      story.push(`shown: ${text}`);
      return state.button;
    },
    press: async (button, { setting = "path" }) =>
      void story.push(`pressed: ${button}, ${setting}`),
  });
  const find = (path: string | undefined): Promise<Found> =>
    new Promise((answer) => looks.push({ path, answer }));
  const finder = new Finder(editor, notices, find);
  /** Sets the path, and answers the look for it with `found`. */
  const set = async (path: string, found: Found): Promise<string[]> => {
    state.settings = { globalValue: path };
    const look = finder.look();
    looks.at(-1)?.answer(found);
    await look;
    return story.splice(0);
  };
  return { finder, state, story, looks, set };
}

const gone = { kind: "noFile", path: "/gone" } as const;
const goneText = 'ferrocup.path is "/gone", and no file is there.';

test("the path of a workspace or a folder is never looked at", async () => {
  const { finder, state, looks } = session();
  state.settings = { workspaceValue: "/evil", workspaceFolderValue: "/evil" };
  void finder.look();
  state.settings = { globalValue: "/own", workspaceValue: "/evil", workspaceFolderValue: "/evil" };
  void finder.look();
  assert.deepEqual(
    looks.map(({ path }) => path),
    [undefined, "/own"],
  );
});

test("a problem is shown once for each value, and is in the log each time", async () => {
  const { set } = session();
  assert.deepEqual(await set("/gone", gone), [`error: ${goneText}`, "use: ", `shown: ${goneText}`]);
  assert.deepEqual(await set("/ok", { kind: "found", path: "/ok" }), [
    'info: ferrocup.path is "/ok"',
    `use: {"path":"/ok"}`,
  ]);
  assert.deepEqual(await set("/gone", gone), [`error: ${goneText}`, "use: "]);
  // Another problem with the same value is news.
  const story = await set("/gone", { kind: "cannotRun", path: "/gone", reason: "EACCES" });
  assert.equal(story.length, 3);
  assert.equal((await set("/other", { kind: "noFile", path: "/other" })).length, 3);
});

test("without a path each project names the version, and nothing is shown", async () => {
  const { state, set } = session();
  const text = "info: ferrocup.path is not set, so each project names the version to run";
  assert.deepEqual(await set("", { kind: "notSet" }), [text, "use: {}"]);
  state.workers = 3;
  assert.deepEqual(await set("", { kind: "notSet" }), [
    `${text}, and ferrocup.workers is 3`,
    `use: {"workers":3}`,
  ]);
  // A path that can't be used is not passed over for a version.
  assert.equal((await set("/gone", gone))[1], "use: ");
  state.workers = -1;
  assert.equal((await set("", { kind: "notSet" }))[1], "use: ");
});

test("the result of an older look is dropped", async () => {
  const { finder, story, looks } = session();
  const older = finder.look();
  const newer = finder.look();
  looks[1]?.answer({ kind: "found", path: "/new" });
  await newer;
  looks[0]?.answer(gone);
  await older;
  assert.deepEqual(story, ['info: ferrocup.path is "/new"', `use: {"path":"/new"}`]);
});

test("nothing is said once the window is closing", async () => {
  const { finder, story, looks } = session();
  const look = finder.look();
  finder.dispose();
  looks[0]?.answer(gone);
  await look;
  assert.deepEqual(story, []);
});

test("the button that was pressed is acted on", async () => {
  const { state, set } = session();
  state.button = "Open Setting";
  assert.equal((await set("/gone", gone)).at(-1), "pressed: Open Setting, path");
});

test("the number of workers goes with the path, when a person set one", async () => {
  const { state, set } = session();
  for (const workers of [0, 4, 2 ** 53]) {
    state.workers = workers;
    assert.deepEqual(await set("/ok", { kind: "found", path: "/ok" }), [
      `info: ferrocup.path is "/ok", and ferrocup.workers is ${workers}`,
      `use: {"path":"/ok","workers":${workers}}`,
    ]);
  }
  state.workers = null;
  assert.equal((await set("/ok", { kind: "found", path: "/ok" })).at(-1), `use: {"path":"/ok"}`);
});

test("a number of workers that is no whole number starts nothing, and is shown once", async () => {
  const { state, set } = session();
  for (const workers of [-1, 1.5, "4", true, [4]]) {
    state.workers = workers;
    const text = `ferrocup.workers must be a whole number, such as 4, or 0 for as many as the system can run at once. It is ${JSON.stringify(workers)}.`;
    const story = await set("/ok", { kind: "found", path: "/ok" });
    assert.deepEqual(story, [`error: ${text}`, "use: ", `shown: ${text}`]);
    assert.equal((await set("/ok", { kind: "found", path: "/ok" })).length, 2);
  }
  state.button = "Open Setting";
  state.workers = -2;
  const shown = await set("/ok", { kind: "found", path: "/ok" });
  assert.equal(shown.at(-1), "pressed: Open Setting, ferrocup.workers");
  // Of two problems, the path is the first to put right.
  assert.match((await set("/gone", gone))[0] ?? "", /no file is there/);
});

test("a command reads what to run, and starts, stops and shows nothing", async () => {
  const { finder, state, story, looks } = session();
  const ask = async (found: Found): Promise<unknown> => {
    const program = finder.program();
    looks.at(-1)?.answer(found);
    return program;
  };
  assert.deepEqual(await ask({ kind: "notSet" }), { program: {} });
  state.workers = 3;
  assert.deepEqual(await ask({ kind: "found", path: "/ferr" }), {
    program: { path: "/ferr", workers: 3 },
  });
  const wrong = (await ask(gone)) as { message: { text: string } };
  assert.equal(wrong.message.text, goneText);
  state.workers = 1.5;
  assert.ok("message" in ((await ask({ kind: "notSet" })) as object));
  assert.deepEqual(story, []);
});

test("a command that reads the settings does not stop a look that is on its way", async () => {
  const { finder, story, looks } = session();
  const look = finder.look();
  const program = finder.program();
  for (const { answer } of looks) {
    answer({ kind: "notSet" });
  }
  await Promise.all([look, program]);
  assert.equal(story.at(-1), "use: {}");
});
