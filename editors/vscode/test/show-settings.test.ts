import assert from "node:assert/strict";
import { test } from "node:test";

import type { Ran } from "../src/ferr.ts";
import { type SettingsEditor, showSettings } from "../src/show-settings.ts";

function session(ran: Ran, more: Partial<SettingsEditor> = {}) {
  const story: string[] = [];
  const editor: SettingsEditor = {
    run: async (folder, line, signal) => {
      assert.equal(signal, undefined);
      story.push(`run ${folder}: ${line(4).join(" ")}`);
      return ran;
    },
    find: async () => ({ kind: "noLine", file: "/p/ferrocup.toml" }),
    isUnsaved: () => false,
    display: async (name, text) => void story.push(`display ${name}: ${text}`),
    noVersion: ({ kind }) => void story.push(`no version ${kind}`),
    show: ({ text }) => void story.push(`show ${text}`),
    ...more,
  };
  return { story, show: () => showSettings("/p/a/X.java", "/p/a", editor) };
}
const ended = (code: number, stdout: string, stderr = ""): Ran => ({
  kind: "ended",
  code,
  signal: null,
  stdout,
  stderr,
});

test("what `ferr config` prints for the file is shown, with paths from the project", async () => {
  const { story, show } = session(ended(0, "java-version = 21\n"));
  await show();
  assert.deepEqual(story, [
    "run /p: config /p/a/X.java",
    "display /p/a/X.java: java-version = 21\n",
  ]);
});

test("changes of the `ferrocup.toml` that are not saved are told of", async () => {
  const { story, show } = session(ended(0, "x"), {
    isUnsaved: (file) => file === "/p/ferrocup.toml",
  });
  await show();
  assert.match(story.at(-1) ?? "", /^show "\/p\/ferrocup\.toml" has changes that are not saved/);
});

test("when there are no settings, all that `ferr` said is shown, and no page", async () => {
  const { story, show } = session(
    ended(2, "", "warning: a link\n\nferrocup.toml:1:1: error: bad\n  |\n"),
  );
  await show();
  assert.deepEqual(story.slice(1), [
    'show There are no settings to show for "/p/a/X.java": warning: a link ferrocup.toml:1:1: error: bad |',
  ]);
  const silent = session(ended(2, ""));
  await silent.show();
  assert.match(silent.story.at(-1) ?? "", /: it ended with exit code 2$/);
});

test("nothing more is said of a run that failed, and none is made without a `ferrocup.toml`", async () => {
  const failed = session({ kind: "failed" });
  await failed.show();
  assert.equal(failed.story.length, 1);
  const none = session(ended(0, "x"), { find: async (folder) => ({ kind: "noFile", folder }) });
  await none.show();
  assert.deepEqual(none.story, ["no version noFile"]);
});
