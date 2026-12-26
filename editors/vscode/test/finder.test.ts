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
  const state: { settings: Inspected; isOpen: boolean; button: Button | undefined } = {
    settings: {},
    isOpen: true,
    button: undefined,
  };
  const editor: Editor = {
    platform: "linux",
    settings: () => ({
      inspect: (name) => (name === "path" ? state.settings : undefined),
      // What VS Code merges from every place. Nothing may ask for it.
      get: () => assert.fail("only `inspect` tells whose value it is"),
    }),
    isHandledFileOpen: () => state.isOpen,
    wait: () => {},
    use: (path) => void story.push(`use: ${path}`),
    info: (text) => void story.push(`info: ${text}`),
    error: (text) => void story.push(`error: ${text}`),
  };
  const notices = new Notices({
    show: async ({ text }) => {
      story.push(`shown: ${text}`);
      return state.button;
    },
    press: async (button) => void story.push(`pressed: ${button}`),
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
const notSetText =
  "Ferrocup needs the path of ferr. Set ferrocup.path to it, such as /usr/local/bin/ferr.";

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
  assert.deepEqual(await set("/gone", gone), [
    `error: ${goneText}`,
    "use: undefined",
    `shown: ${goneText}`,
  ]);
  assert.deepEqual(await set("/ok", { kind: "found", path: "/ok" }), [
    'info: ferrocup.path is "/ok"',
    "use: /ok",
  ]);
  assert.deepEqual(await set("/gone", gone), [`error: ${goneText}`, "use: undefined"]);
  // Another problem with the same value is news.
  const story = await set("/gone", { kind: "cannotRun", path: "/gone", reason: "EACCES" });
  assert.equal(story.length, 3);
  assert.equal((await set("/other", { kind: "noFile", path: "/other" })).length, 3);
});

test("a path that is not set is shown only once a file that Ferrocup handles is open", async () => {
  const { finder, state, story, set } = session();
  state.isOpen = false;
  assert.deepEqual(await set("", { kind: "notSet" }), [`error: ${notSetText}`, "use: undefined"]);
  await finder.tell();
  assert.deepEqual(story, []);
  state.isOpen = true;
  await finder.tell();
  await finder.tell();
  assert.deepEqual(story, [`shown: ${notSetText}`]);
});

test("a path that is set wrongly is shown with no file open", async () => {
  const { state, set } = session();
  state.isOpen = false;
  assert.equal((await set("/gone", gone)).length, 3);
});

test("a document opened during a look brings up nothing of the look before it", async () => {
  const { finder, state, story, looks, set } = session();
  state.isOpen = false;
  await set("", { kind: "notSet" });
  state.isOpen = true;
  const look = finder.look();
  await finder.tell();
  assert.deepEqual(story, []);
  looks.at(-1)?.answer({ kind: "found", path: "/ok" });
  await look;
  assert.deepEqual(story, ['info: ferrocup.path is "/ok"', "use: /ok"]);
});

test("the result of an older look is dropped", async () => {
  const { finder, story, looks } = session();
  const older = finder.look();
  const newer = finder.look();
  looks[1]?.answer({ kind: "found", path: "/new" });
  await newer;
  looks[0]?.answer(gone);
  await older;
  assert.deepEqual(story, ['info: ferrocup.path is "/new"', "use: /new"]);
});

test("nothing is said once the window is closing", async () => {
  const { finder, story, looks } = session();
  const look = finder.look();
  finder.dispose();
  looks[0]?.answer(gone);
  await look;
  await finder.tell();
  assert.deepEqual(story, []);
});

test("a problem that was found before the window closes is not shown after it", async () => {
  const { finder, state, story, set } = session();
  state.isOpen = false;
  await set("", { kind: "notSet" });
  finder.dispose();
  state.isOpen = true;
  await finder.tell();
  assert.deepEqual(story, []);
});

test("the button that was pressed is acted on", async () => {
  const { state, set } = session();
  state.button = "Open Setting";
  assert.equal((await set("/gone", gone)).at(-1), "pressed: Open Setting");
});
