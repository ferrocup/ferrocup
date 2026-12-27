import assert from "node:assert/strict";
import { test } from "node:test";

import { type Answer, type Asking, Downloads, type Met, ownAsking } from "../src/downloads.ts";
import type { Obtained } from "../src/install.ts";
import type { Target } from "../src/signature.ts";

const TARGET = "aarch64-apple-darwin";
const settle = (): Promise<void> => new Promise((resolve) => setImmediate(resolve));

/** Downloads whose settings and outcomes a test chooses, and the story of what they did. */
function session(asking?: Asking) {
  const story: string[] = [];
  const installed: Obtained = { kind: "installed", folder: "/cache/it" };
  const state = {
    asking: asking as Asking | undefined,
    outcome: installed as Obtained,
    /** Done when a download is. */
    gate: Promise.resolve(),
    canSet: true,
    isNeeded: true,
    /** The same, once the setting was set to `always`. */
    isNeededLater: true,
  };
  const offers: ((answer?: Answer) => void)[] = [];
  const downloads: Downloads = new Downloads({
    asking: () => state.asking,
    isNeeded: () => state.isNeeded,
    offer: (text) => {
      const isOther = text.includes("the other one");
      story.push(`offer ${/\d+\.\d+\.\d+/.exec(text)}${isOther ? ", another build" : ""}`);
      return new Promise((resolve) => offers.push(resolve));
    },
    setAlways: async () => {
      story.push("set always");
      if (!state.canSet) {
        throw new Error("the file is read-only");
      }
      state.asking = "always";
      downloads.changed();
      state.isNeeded = state.isNeededLater;
    },
    obtain: async (version, target) => {
      story.push(`obtain ${version} ${target}`);
      await state.gate;
      return state.outcome;
    },
    tell: ({ cause }) => void story.push(`tell ${cause}`),
    info: () => {},
    error: (text) => void story.push(text),
  });
  const need = (version = "1.0.0", target: Target = TARGET): Promise<Met> =>
    downloads.need(version, target);
  /** Needs a build, and answers the offer for it. */
  const answered = async (answer?: Answer): Promise<Met> => {
    const result = need();
    await settle();
    assert.equal(offers.length, 1, "it is offered");
    offers.pop()?.(answer);
    return result;
  };
  return { story, state, offers, downloads, need, answered };
}

test("only a person's own value counts, and any that is none of the three asks", () => {
  assert.equal(ownAsking(undefined), "ask");
  assert.equal(ownAsking({ workspaceValue: "always", workspaceFolderValue: "always" }), "ask");
  assert.equal(ownAsking({ globalValue: "never", workspaceValue: "always" }), "never");
  assert.equal(ownAsking({ globalValue: "always" }), "always");
  for (const value of ["", "Always", true, null, ["always"], {}]) {
    assert.equal(ownAsking({ globalValue: value }), "ask");
  }
});

test("with `ask` nothing is downloaded before the answer", async () => {
  const { story, need, offers } = session("ask");
  const result = need();
  await settle();
  assert.deepEqual(story, ["offer 1.0.0"]);
  offers[0]?.("Download");
  assert.equal(await result, true);
  assert.deepEqual(story, ["offer 1.0.0", `obtain 1.0.0 ${TARGET}`]);
});

test("with `always` nothing is asked, and with `never` nothing is downloaded", async () => {
  const always = session("always");
  assert.equal(await always.need(), true);
  assert.deepEqual(always.story, [`obtain 1.0.0 ${TARGET}`]);
  const never = session("never");
  assert.equal(await never.need(), false);
  assert.deepEqual(never.story, ["tell version 1.0.0 notInstalled"]);
});

test("while a path is set nothing is offered, downloaded or told", async () => {
  const { story, need } = session();
  assert.equal(await need(), false);
  assert.deepEqual(story, []);
});

test("`Always Download` sets the setting, and another version is not asked for", async () => {
  const { story, answered, need } = session("ask");
  assert.equal(await answered("Always Download"), true);
  assert.equal(await need("2.0.0"), true);
  const obtained = ["1.0.0", "2.0.0"].map((version) => `obtain ${version} ${TARGET}`);
  assert.deepEqual(story, ["offer 1.0.0", "set always", ...obtained]);
});

test("a setting that can't be written does not stop the download", async () => {
  const { story, state, answered } = session("ask");
  state.canSet = false;
  assert.equal(await answered("Always Download"), true);
  assert.match(story[2] ?? "", /could not be set: Error: the file is read-only/);
  assert.equal(story[3], `obtain 1.0.0 ${TARGET}`);
});

test("`Not Now`, or closing the offer, holds for that version", async () => {
  for (const answer of ["Not Now", undefined] as const) {
    const { story, answered, need, offers } = session("ask");
    assert.equal(await answered(answer), false);
    assert.deepEqual(story.splice(0), ["offer 1.0.0"]);
    assert.equal(await need(), false);
    assert.deepEqual(story.splice(0), ["tell version 1.0.0 notInstalled"]);
    const other = need("2.0.0");
    await settle();
    assert.deepEqual(story, ["offer 2.0.0"]);
    offers.pop()?.();
    assert.equal(await other, false);
  }
});

test("a download that failed is offered at the next need, whatever the setting", async () => {
  const { story, state, need, answered } = session("always");
  state.outcome = { kind: "failed", reason: "the network is down" };
  assert.equal(await need(), false);
  assert.deepEqual(story.splice(0), [`obtain 1.0.0 ${TARGET}`, "tell version 1.0.0 failed"]);
  state.outcome = { kind: "installed", folder: "/cache/it" };
  assert.equal(await answered("Download"), true);
  assert.deepEqual(story, ["offer 1.0.0", `obtain 1.0.0 ${TARGET}`]);
});

test("a build that was downloaded and is gone is not downloaded over and over", async () => {
  const { story, need, answered } = session("always");
  assert.equal(await need(), true);
  // Such as when its check fails before the start.
  assert.equal(await answered("Not Now"), false);
  assert.deepEqual(story, [`obtain 1.0.0 ${TARGET}`, "offer 1.0.0"]);
});

test("two needs for one build are one offer and one download", async () => {
  const { story, need, offers } = session("ask");
  // The offer of the first may be out of sight, so the second shows it again.
  const both = Promise.all([need(), need()]);
  await settle();
  assert.deepEqual(story.splice(0), ["offer 1.0.0", "offer 1.0.0"]);
  // VS Code closes the older one.
  offers[0]?.();
  await settle();
  offers[1]?.("Download");
  assert.deepEqual(await both, [true, true]);
  assert.deepEqual(story, [`obtain 1.0.0 ${TARGET}`]);
});

test("a setting that changes while the offer waits answers it", async () => {
  const outcomes = [
    ["always", true, `obtain 1.0.0 ${TARGET}`],
    ["never", false, "tell version 1.0.0 notInstalled"],
    // A path was set.
    [undefined, false, undefined],
  ] as const;
  for (const [asking, isInstalled, last] of outcomes) {
    const { story, state, need, offers, downloads } = session("ask");
    const result = need();
    await settle();
    state.asking = asking;
    downloads.changed();
    assert.equal(await result, isInstalled);
    assert.deepEqual(story.splice(0), ["offer 1.0.0", ...(last === undefined ? [] : [last])]);
    // The offer can't be taken back, and what is pressed on it then does nothing.
    offers[0]?.("Always Download");
    await settle();
    assert.deepEqual(story, []);
  }
});

test("an offer is shown again when it is needed again, and an old answer is not used", async () => {
  const { story, state, need, offers, downloads } = session("ask");
  const first = need();
  await settle();
  state.asking = undefined;
  downloads.changed();
  assert.equal(await first, false);
  state.asking = "ask";
  const second = need();
  await settle();
  assert.deepEqual(story, ["offer 1.0.0", "offer 1.0.0"]);
  offers[0]?.("Download");
  await settle();
  assert.equal(story.length, 2);
  offers[1]?.("Download");
  assert.equal(await second, true);
});

test("nothing is downloaded that no file waits for any more, and the next need offers it", async () => {
  // Such as when the project names another version meanwhile, or another window installed it.
  for (const how of ["Download", "Always Download", "setting"] as const) {
    const { story, state, need, offers, downloads } = session("ask");
    const result = need();
    await settle();
    state.isNeeded = false;
    if (how === "setting") {
      state.asking = "always";
      downloads.changed();
    } else {
      offers[0]?.(how);
    }
    assert.equal(await result, "notNeeded");
    assert.ok(!story.some((line) => line.startsWith("obtain")), story.join("\n"));
    // It is neither a failure nor "Not Now".
    state.isNeeded = true;
    state.asking = "ask";
    const next = need();
    await settle();
    assert.equal(story.at(-1), "offer 1.0.0");
    offers[1]?.("Download");
    assert.equal(await next, true);
  }
});

test("a version that no open file needs is neither offered nor downloaded", async () => {
  // Such as when the setting changes after the file was closed, and each version is tried again.
  for (const asking of ["always", "ask", "never"] as const) {
    const { story, state, need } = session(asking);
    state.isNeeded = false;
    assert.equal(await need(), "notNeeded");
    assert.deepEqual(story, []);
  }
  const { story, state, need } = session("always");
  state.isNeeded = false;
  await need();
  state.isNeeded = true;
  assert.equal(await need(), true);
  assert.deepEqual(story, [`obtain 1.0.0 ${TARGET}`]);
});

test("an answer counts for nothing once the settings forbid a download", async () => {
  // The answer comes before the change is told of.
  for (const asking of ["never", undefined] as const) {
    const { story, state, need, offers } = session("ask");
    const result = need();
    await settle();
    state.asking = asking;
    offers[0]?.("Always Download");
    assert.equal(await result, false);
    assert.ok(!story.some((line) => /^(obtain|set)/.test(line)));
  }
});

test("a person who sets `always` later has answered what was turned down", async () => {
  const { story, state, answered, need, downloads } = session("ask");
  await answered("Not Now");
  state.asking = "always";
  downloads.changed();
  assert.equal(await need(), true);
  assert.deepEqual(story, ["offer 1.0.0", `obtain 1.0.0 ${TARGET}`]);
});

test("`Always Download` goes on while the setting's change starts the server again", async () => {
  const { story, state, need, offers } = session("ask");
  const result = need();
  await settle();
  // It looks for a copy then, and has not failed yet.
  state.isNeededLater = false;
  offers[0]?.("Always Download");
  assert.equal(await result, true);
  assert.deepEqual(story, ["offer 1.0.0", "set always", `obtain 1.0.0 ${TARGET}`]);
});

test("a change of another setting takes back no answer, and tries no download again", async () => {
  const { story, need, answered, downloads } = session("ask");
  await answered("Not Now");
  downloads.changed();
  assert.equal(await need(), false);
  assert.deepEqual(story, ["offer 1.0.0", "tell version 1.0.0 notInstalled"]);

  const always = session("always");
  always.state.outcome = { kind: "failed", reason: "the network is down" };
  await always.need();
  always.downloads.changed();
  // Also when a path was set for a while.
  always.state.asking = undefined;
  always.downloads.changed();
  always.state.asking = "always";
  always.downloads.changed();
  assert.equal(await always.answered("Not Now"), false);
  assert.equal(always.story.at(-1), "offer 1.0.0");
});

test("a person who sets `always` anew has a failed download tried again", async () => {
  const { story, state, need, downloads } = session("always");
  state.outcome = { kind: "notARelease" };
  await need();
  for (const asking of ["ask", "always"] as const) {
    state.asking = asking;
    downloads.changed();
  }
  await need();
  const each = [`obtain 1.0.0 ${TARGET}`, "tell version 1.0.0 notARelease"];
  assert.deepEqual(story, [...each, ...each]);
});

test("each build of a version is a need of its own", async () => {
  const { story, need, state } = session("always");
  assert.ok(await need());
  assert.ok(await need("1.0.0", "x86_64-unknown-linux-musl"));
  assert.equal(story.length, 2);
  state.outcome = { kind: "noKeys" };
  assert.equal(await need("2.0.0"), false);
  assert.equal(story.at(-1), "tell noKeys");
});

test("a second build is offered as another one, once the first was installed", async () => {
  const musl = "x86_64-unknown-linux-musl";
  const { story, state, need, offers } = session("ask");
  const get = async (target?: Target): Promise<void> => {
    const result = need("1.0.0", target);
    await settle();
    offers.pop()?.("Download");
    await result;
  };
  state.outcome = { kind: "failed", reason: "the network is down" };
  await get();
  await get(musl);
  state.outcome = { kind: "installed", folder: "/cache/it" };
  await get();
  await get(musl);
  const offered = story.filter((line) => line.startsWith("offer"));
  const plain = "offer 1.0.0";
  assert.deepEqual(offered, [plain, plain, plain, `${plain}, another build`]);
});

test("a change to `always` takes back `Not Now` for later failures too", async () => {
  const { story, state, need, answered, downloads } = session("ask");
  await answered("Not Now");
  state.asking = "always";
  downloads.changed();
  state.outcome = { kind: "failed", reason: "the network is down" };
  await need();
  story.length = 0;
  await answered("Not Now");
  assert.deepEqual(story, ["offer 1.0.0"]);
});

test("a download that fails once a path is set is not told of", async () => {
  const { story, state, need } = session("always");
  const gate = Promise.withResolvers<void>();
  state.gate = gate.promise;
  state.outcome = { kind: "failed", reason: "the network is down" };
  const result = need();
  await settle();
  state.asking = undefined;
  gate.resolve();
  assert.equal(await result, false);
  assert.deepEqual(story, [`obtain 1.0.0 ${TARGET}`]);
});
