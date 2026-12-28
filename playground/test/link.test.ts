import assert from "node:assert/strict";
import { test } from "node:test";
import { deflateRawSync } from "node:zlib";

import { MOST_BYTES, fromFragment, toFragment } from "../src/link.ts";

const packed = (json: string): string => `1.${deflateRawSync(json).toString("base64url")}`;

test("a link gives back the texts that it was made from", async () => {
  for (const [java, configuration] of [
    ["", ""],
    ["class A {}\n", "java-version = 21\n"],
    ["// \u{fc}\u{1f980} \0 \ud800 \r\n\t</textarea>", '"\\'],
    ["x".repeat(100_000), "#"],
  ] as const) {
    const fragment = await toFragment({ java, configuration });
    assert.match(fragment, /^1\.[A-Za-z0-9_-]+$/);
    assert.deepEqual(await fromFragment(fragment), { java, configuration });
  }
});

// Never change this one: links like it stand in issues. A new form gets a test of its own.
test("a link of the first form is read", async () => {
  assert.deepEqual(
    await fromFragment(
      "1.q1bKSixLVLJSSs5JLC5WcKyujclT0lFKzs9Ly0wvLUosyczPU7ICK9ItSy0qzszPU7BVMDKMyUtLLSrKTy4tQBKOUTLQM9AzjFGKyVOqBQA",
    ),
    {
      java: "class A{}\n",
      configuration: 'java-version = 21\nferrocup-version = "0.0.1"\n',
    },
  );
});

test("data that is not of a link is refused", async () => {
  const good = packed('{"java":"a","configuration":"b"}');
  assert.ok(await fromFragment(good));
  for (const bad of [
    "",
    "java",
    "1",
    "1.",
    "1.!",
    good.replace("1.", "2."),
    good.replace("1.", "11."),
    good.slice(0, -4),
    packed(""),
    packed("null"),
    packed("[]"),
    packed('{"java":"a"}'),
    packed('{"java":1,"configuration":"b"}'),
  ]) {
    assert.equal(await fromFragment(bad), undefined, bad);
  }
});

test("data that expands to too much is refused", async () => {
  const filled = (length: number): string => {
    const empty = '{"java":"","configuration":""}';
    return packed(empty.replace('""', `"${"a".repeat(length - empty.length)}"`));
  };
  assert.ok(await fromFragment(filled(MOST_BYTES)));
  assert.equal(await fromFragment(filled(MOST_BYTES + 1)), undefined);
  assert.equal(await fromFragment(filled(MOST_BYTES * 50)), undefined);
});
