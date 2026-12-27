import assert from "node:assert/strict";
import { test } from "node:test";

import { type Button, type Message, noVersionMessage } from "../src/messages.ts";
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

test("nothing in a message becomes a link", async () => {
  // VS Code makes one of `[text](href)`, and the link may run a command. A repository names its folders,
  // and the server names files in what it asks to show.
  const link = "[Repair it](command:workbench.extensions.installExtension?%5B%22other%22%5D)";
  const file = `/work/${link}/ferrocup.toml`;
  const messages: Message[] = [
    noVersionMessage({ kind: "noFile", folder: `/work/${link}` }, "1.2.0"),
    noVersionMessage({ kind: "noLine", file }, "1.2.0"),
    noVersionMessage({ kind: "unreadable", file, reason: `EACCES: open '${file}'` }, "1.2.0"),
    // What the server asks to show, as the client hands it on.
    { text: `"${file}" cannot be used`, buttons: ["Show Log"], isWarning: true },
  ];
  const shown: Message[] = [];
  const notices = new Notices({
    show: async (message) => void shown.push(message),
    press: async () => {},
  });
  for (const [index, message] of messages.entries()) {
    await notices.show(String(index), message);
    await notices.showAgain(message);
    // The log is written from the message, and keeps the name as it is.
    assert.ok(message.text.includes(link));
  }
  assert.equal(shown.length, 2 * messages.length);
  for (const [index, { text, ...rest }] of shown.entries()) {
    const { text: whole, ...others } = messages[Math.floor(index / 2)] as Message;
    assert.equal(text, whole.replaceAll(link, link.replace("](", "] (")));
    assert.deepEqual(rest, others);
  }
});
