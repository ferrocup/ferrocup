import assert from "node:assert/strict";
import { test } from "node:test";

import type { Ran } from "../src/ferr.ts";
import { type FormatEditor, FormatProject, type Unsaved } from "../src/format-project.ts";

const ended = (code: number | null, stdout = "", stderr = ""): Ran => ({
  kind: "ended",
  code,
  signal: code === null ? "SIGKILL" : null,
  stdout,
  stderr,
});

/** An editor that keeps what it was asked to do. `runs` are the outcomes of the runs, in order. */
function session(runs: Ran[], more: Partial<FormatEditor> & { workers?: number } = {}) {
  const story: string[] = [];
  const editor: FormatEditor = {
    platform: "linux",
    run: async (folder, line, signal) => {
      const kind = signal === undefined ? "for good" : "";
      story.push(`run ${folder}: ${line(more.workers).join(" ")} ${kind}`.trim());
      return runs.shift() ?? assert.fail("one run too many");
    },
    unsaved: () => [],
    ask: async ({ text }) => {
      story.push(`ask ${text}`);
      return true;
    },
    progress: async (title, canCancel, work) => {
      story.push(`${title}${canCancel ? "" : ", not to be cancelled"}`);
      return work(new AbortController().signal);
    },
    show: ({ text, isNews, isWarning }) =>
      void story.push(`${isNews ? "news" : isWarning ? "warning" : "error"} ${text}`),
    ...more,
  };
  const format = new FormatProject(editor);
  return { story, format, run: () => format.run(async () => "/p") };
}

const CHECK = ['Checking "/p"', "run /p: fmt --check /p"];
const FORMAT = ['Formatting "/p"', "run /p: fmt /p"];

test("it counts what would change, asks, and formats", async () => {
  const { story, run } = session([
    ended(2, "a/X.java\nY.java\n", "2 files would change\n"),
    ended(0, "", "2 files written\n"),
  ]);
  await run();
  assert.deepEqual(story, [
    ...CHECK,
    'ask 2 files in "/p" would change. Format them?',
    ...FORMAT,
    'news Formatted "/p": 2 files written',
  ]);
});

test("nothing is written when the answer is no", async () => {
  const { story, run } = session([ended(2, "X.java\n")], {
    ask: async ({ text, detail, button }) => {
      story.push(text, button);
      assert.match(detail, /^Undo in the editor/);
      return false;
    },
  });
  await run();
  assert.deepEqual(story, [...CHECK, '1 file in "/p" would change. Format it?', "Format"]);
});

test("without a file that would change it asks nothing", async () => {
  // The line that only explains the one before it is not the summary.
  const { story, run } = session([ended(0, "", "warning: nothing\r\n  = help: do this\r\n")]);
  await run();
  assert.deepEqual(story, [...CHECK, 'news Nothing to format in "/p": warning: nothing']);
  const reported = session([ended(3, "", "X.java:1:1: error: bad\n\n1 reported\n")]);
  await reported.run();
  assert.equal(
    reported.story.at(-1),
    'warning Nothing was formatted in "/p", and Ferrocup reported a problem there: 1 reported',
  );
});

test("files that are reported are told of before and after", async () => {
  const details: string[] = [];
  const { story, run } = session([ended(3, "X.java\n", "c\n"), ended(3, "", "d\n")], {
    ask: async ({ detail }) => details.push(detail) > 0,
  });
  await run();
  assert.match(
    details.join(""),
    /^Ferrocup reported a problem with others, which stay as they are/,
  );
  assert.equal(
    story.at(-1),
    'warning Not all of "/p" was formatted, because Ferrocup reported a problem: d',
  );
});

test("the number of workers goes to both runs", async () => {
  const { story, run } = session([ended(2, "X\n"), ended(0)], { workers: 0 });
  await run();
  assert.deepEqual(
    story.filter((text) => text.startsWith("run")),
    ["run /p: fmt --check --threads 0 /p", "run /p: fmt --threads 0 /p"],
  );
});

test("a check that ends in another way is told of, and nothing follows it", async () => {
  for (const [outcome, words] of [
    [ended(1, "X\n", "error: no such option\n  = help\n"), "error: no such option = help"],
    [ended(1, "X\n"), "it ended with exit code 1"],
    [ended(4, "X\n"), "its output could not be read"],
    [ended(5, "X\n", "a\n"), "it ended with exit code 5. It said: a"],
    [ended(101, "X\n", "panic"), "Ferrocup itself failed, which is a bug"],
    [ended(null, "X\n"), "it was ended by SIGKILL"],
  ] as const) {
    const { story, run } = session([outcome]);
    await run();
    assert.deepEqual(story, [...CHECK, `error "/p" could not be formatted: ${words}`]);
  }
});

test("a run that ends in another way says whether files may have been written", async () => {
  const broke = 'error Formatting "/p" broke off, and some of its files may have been written:';
  for (const [outcome, words] of [
    // It read no file.
    [ended(1, "", "error: no\n"), 'error "/p" could not be formatted: error: no'],
    [
      // The order that `ferr` writes in.
      ended(101, "", "3 files written\n\nerror: Ferrocup failed, and that is a bug in Ferrocup\n"),
      'error Ferrocup itself failed on a part of "/p", which is a bug. Other files may have been formatted.',
    ],
    // What it wrote is about a file, and not about how it ended.
    [
      ended(null, "", "X.java: error: b\n"),
      `${broke} it was ended by SIGKILL. It said: X.java: error: b`,
    ],
    [ended(134), `${broke} it ended with exit code 134`],
  ] as const) {
    const { story, run } = session([ended(2, "X\n"), outcome]);
    await run();
    assert.equal(story.at(-1), words);
  }
});

test("a run that is cancelled before it can say so was stopped, and one that is not was not", async () => {
  for (const [isCancelled, signal, words] of [
    [true, "SIGINT", /^warning Stopped before all of "\/p" was formatted\.$/],
    [false, "SIGINT", /^error Formatting "\/p" broke off, .*: it was ended by SIGINT$/],
    [true, "SIGKILL", /^error Formatting "\/p" broke off, .*: it was ended by SIGKILL$/],
  ] as const) {
    const killed: Ran = { kind: "ended", code: null, signal, stdout: "", stderr: "" };
    const { story, run } = session([ended(2, "X\n"), killed], {
      progress: async (title, _canCancel, work) => {
        const cancel = new AbortController();
        if (isCancelled && title.startsWith("Formatting")) {
          cancel.abort();
        }
        return work(cancel.signal);
      },
    });
    await run();
    assert.match(story.at(-1) ?? "", words);
  }
});

test("nothing more is said of a run that failed or never started", async () => {
  for (const outcome of [{ kind: "failed" }, { kind: "cancelled" }] as const) {
    const check = session([outcome]);
    await check.run();
    assert.deepEqual(check.story, CHECK);
    const format = session([ended(2, "X\n"), outcome]);
    await format.run();
    assert.deepEqual(format.story.slice(-2), FORMAT);
  }
});

test("a check that is cancelled asks nothing, whatever it still gave", async () => {
  const cancel = new AbortController();
  const { story, run } = session([ended(2, "X\n")], {
    progress: async (_title, _canCancel, work) => {
      const working = work(cancel.signal);
      cancel.abort();
      return working;
    },
  });
  await run();
  assert.deepEqual(story, [CHECK[1]]);
});

test("a run that was cancelled while it wrote says how far it came", async () => {
  const { story, run } = session([ended(2, "X\n"), ended(5, "", "error: stopped\n\n3 written\n")]);
  await run();
  assert.equal(story.at(-1), 'warning Stopped before all of "/p" was formatted: 3 written');
});

test("on Windows only the check can be cancelled", async () => {
  const { story, run } = session([ended(2, "X\n"), ended(0)], { platform: "win32" });
  await run();
  assert.deepEqual(story.slice(0, 2), CHECK);
  assert.ok(story.includes('Formatting "/p", not to be cancelled'));
  assert.ok(story.includes("run /p: fmt /p for good"));
});

test("unsaved files are saved first, and again when a person typed during the check", async () => {
  const left: Unsaved[][] = [[], ["A", "B"], ["A"]].map((names) =>
    names.map((name) => ({ name, save: async () => story.push(`save ${name}`) > 0 })),
  );
  const { story, run } = session([ended(2, "X\n"), ended(0)], { unsaved: () => left.pop() ?? [] });
  await run();
  assert.deepEqual(story.slice(0, 9), [
    'ask "A" has unsaved changes. Save, and go on?',
    "save A",
    ...CHECK,
    'ask 1 file in "/p" would change. Format it?',
    "ask 2 files of the project have unsaved changes. Save, and go on?",
    "save A",
    "save B",
    FORMAT[0],
  ]);
});

test("nothing runs when a file is not to be saved, or can't be", async () => {
  const unsaved = (isSaved: boolean) => () => [{ name: "A", save: async () => isSaved }];
  const no = session([], { unsaved: unsaved(true), ask: async () => false });
  await no.run();
  assert.deepEqual(no.story, []);
  const stuck = session([], { unsaved: unsaved(false) });
  await stuck.run();
  assert.equal(stuck.story.at(-1), 'error "A" was not saved, so nothing was formatted.');
});

test("one runs at a time, and another can run after it, also after one that failed", async () => {
  const picked = Promise.withResolvers<string | undefined>();
  const { story, format, run } = session([ended(0)]);
  const first = format.run(() => picked.promise);
  await run();
  assert.match(story.join(), /^warning Ferrocup is still formatting a project/);
  picked.reject(new Error("no"));
  await assert.rejects(first);
  await run();
  assert.match(story.at(-1) ?? "", /^news Nothing to format/);
});
