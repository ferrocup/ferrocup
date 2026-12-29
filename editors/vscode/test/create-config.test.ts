import assert from "node:assert/strict";
import {
  chmodSync,
  existsSync,
  mkdirSync,
  readFileSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import * as path from "node:path";
import { test } from "node:test";

import {
  type CreateEditor,
  JAVA_VERSIONS,
  createConfig,
  printedVersion,
} from "../src/create-config.ts";
import { VERSION_LINE } from "../src/version.ts";
import { newPlace } from "./folders.ts";

/** An editor with an empty folder open, that keeps what it was asked to do. */
function session(more: Partial<CreateEditor> = {}) {
  const folder = newPlace().temporary;
  const file = path.join(folder, "ferrocup.toml");
  const story: string[] = [];
  const editor: CreateEditor = {
    open: [folder],
    pickFolder: () => assert.fail("there is one folder"),
    pickJava: async (versions) => versions.find(({ version }) => version === 17),
    find: async (at) => ({ kind: "noFile", folder: at }),
    ask: async ({ text }) => {
      story.push(`ask ${text}`);
      return true;
    },
    ferrocup: async (at) => {
      story.push(`version for ${path.relative(folder, at)}`);
      return "1.2.3";
    },
    show: async (shown) => void story.push(`show ${path.relative(folder, shown)}`),
    say: ({ text }) => {
      // One is a mistake here, unless a test is about it.
      assert.doesNotMatch(text, /did not get to its end/);
      story.push(`say ${text}`);
    },
    ...more,
  };
  return { folder, file, story, editor };
}

test("the versions of Java are those that Ferrocup reads, long-term support first", () => {
  const crate = path.join(import.meta.dirname, "../../../crates/ferrocup_java_version/src/lib.rs");
  const text = readFileSync(crate, "utf8");
  const known = (name: string): number =>
    Number(new RegExp(`pub const ${name}: Self = Self::JAVA_([0-9]+);`).exec(text)?.[1]);
  const [oldest, newest] = [known("OLDEST"), known("NEWEST")];
  const all = Array.from({ length: newest - oldest + 1 }, (_none, index) => oldest + index);
  const versions = JAVA_VERSIONS.map(({ version }) => version);
  assert.deepEqual(
    [...versions].sort((a, b) => a - b),
    all,
  );
  assert.deepEqual(versions.slice(0, 6), [25, 21, 17, 11, 8, newest]);
  assert.deepEqual(
    JAVA_VERSIONS.filter(({ description }) => description !== "").map(({ label }) => label),
    ["Java 25", "Java 21", "Java 17", "Java 11", "Java 8"],
  );
});

test("the file has the two lines that are required, and is shown", async () => {
  const { file, story, editor } = session();
  await createConfig(editor);
  const text = readFileSync(file, "utf8");
  assert.equal(text, 'ferrocup-version = "1.2.3"\njava-version = 17\n');
  assert.equal(VERSION_LINE.exec(text)?.[1], "1.2.3");
  assert.deepEqual(story, ["version for ", "show ferrocup.toml"]);
});

test("a file that is there is shown and never replaced", async () => {
  const { file, story, editor } = session({ pickJava: () => assert.fail("nothing is written") });
  writeFileSync(file, "mine");
  await createConfig(editor);
  assert.deepEqual(story, ["show ferrocup.toml"]);
  assert.equal(readFileSync(file, "utf8"), "mine");
});

test("a file that came while a person chose is not replaced either", async () => {
  const { file, story, editor } = session({
    pickJava: async () => {
      writeFileSync(file, "mine");
      return { version: 21 };
    },
  });
  await createConfig(editor);
  assert.equal(readFileSync(file, "utf8"), "mine");
  assert.equal(story.at(-1), "show ferrocup.toml");
});

test("nothing is written through a link", { skip: process.platform === "win32" }, async () => {
  const { folder, file, editor } = session({
    pickJava: async () => {
      symlinkSync(path.join(folder, "elsewhere"), file);
      return { version: 21 };
    },
  });
  await createConfig(editor);
  assert.ok(!existsSync(path.join(folder, "elsewhere")));
});

test("when one further up applies, a person is asked first", async () => {
  const above = "/up/ferrocup.toml";
  for (const isYes of [true, false]) {
    const { folder, file, story, editor } = session({
      find: async () => ({ kind: "noLine", file: above }),
      ask: async ({ text }) => {
        story.push(text);
        return isYes;
      },
    });
    await createConfig(editor);
    assert.ok(story[0]?.startsWith(`"${above}" already applies to "${folder}"`), story[0]);
    assert.equal(existsSync(file), isYes);
  }
});

test("a person who picks nothing gets nothing", async () => {
  for (const more of [
    { pickJava: async () => undefined },
    { ferrocup: async () => undefined },
    { open: ["/a", "/b"], pickFolder: async () => undefined },
  ]) {
    const { file, story, editor } = session(more);
    await createConfig(editor);
    assert.ok(!existsSync(file));
    assert.ok(!story.some((text) => text.startsWith("show")));
  }
});

test("the folder is the one that is given, or else the one that is picked", async () => {
  const { folder, story, editor } = session();
  const [one, two] = ["one", "two"].map((name) => path.join(folder, name));
  assert.ok(one !== undefined && two !== undefined);
  mkdirSync(one);
  mkdirSync(two);
  const open = [folder, one, two];
  await createConfig({ ...editor, open, pickFolder: async (folders) => folders[1] });
  await createConfig({ ...editor, open }, two);
  assert.deepEqual(
    story.filter((text) => text.startsWith("show")),
    [`show ${path.join("one", "ferrocup.toml")}`, `show ${path.join("two", "ferrocup.toml")}`],
  );
  const none = session({ open: [] });
  await createConfig(none.editor);
  assert.match(none.story.join(), /^say Open the folder of a project first/);
});

test(
  "a folder that can't be written to is told of",
  {
    // The system's own rules hold for nobody else.
    skip: process.platform === "win32" || process.getuid?.() === 0,
  },
  async () => {
    const { folder, story, editor } = session();
    chmodSync(folder, 0o555);
    try {
      await createConfig(editor);
    } finally {
      chmodSync(folder, 0o755);
    }
    assert.match(story.at(-1) ?? "", /^say ".*ferrocup\.toml" could not be created: EACCES/);
  },
);

test("only what `ferr --version` prints is a version", () => {
  assert.equal(printedVersion("ferr 0.12.3\n"), "0.12.3");
  assert.equal(printedVersion("ferr 0.12.3\r\n"), "0.12.3");
  for (const text of [
    "",
    "0.1.2\n",
    "ferrum 0.1.2\n",
    "ferr 0.1\n",
    'ferr 0.1.2"\n',
    "ferr 0.1.2\nx\n",
  ]) {
    assert.equal(printedVersion(text), undefined, text);
  }
});

test("an error of the editor is told of, because a button has nobody else to tell", async () => {
  const said: string[] = [];
  const { file, editor } = session({
    show: () => Promise.reject(new Error("no tab")),
    say: ({ text }) => void said.push(text),
  });
  await createConfig(editor);
  assert.ok(existsSync(file));
  assert.deepEqual(said, ["Create ferrocup.toml did not get to its end: no tab"]);
});
