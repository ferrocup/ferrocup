import assert from "node:assert/strict";
import { test } from "node:test";

import type { Button } from "../src/messages.ts";
import { Notices } from "../src/notices.ts";

test("a message is shown once for its cause, and its button is acted on", async () => {
  const story: string[] = [];
  const answers: (Button | undefined)[] = ["Show Log", undefined];
  const notices = new Notices({
    show: async ({ text }) => {
      story.push(`shown: ${text}`);
      return answers.shift();
    },
    press: async (button) => void story.push(`pressed: ${button}`),
  });
  await notices.show("a", { text: "one", buttons: ["Show Log"] });
  await notices.show("a", { text: "two", buttons: [] });
  await notices.show("b", { text: "three", buttons: [] });
  assert.deepEqual(story.splice(0), ["shown: one", "pressed: Show Log", "shown: three"]);
  await notices.showAgain({ text: "one", buttons: [] });
  await notices.showAgain({ text: "one", buttons: [] });
  assert.deepEqual(story.splice(0), ["shown: one", "shown: one"]);
  notices.forget();
  await notices.show("a", { text: "four", buttons: [] });
  await notices.show("a", { text: "four", buttons: [] });
  assert.deepEqual(story, ["shown: four"]);
});
