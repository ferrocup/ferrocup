// What README.md, which the registries show for the extension, says of a version and of the user guide.

import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import * as path from "node:path";
import { test } from "node:test";

import manifest from "../package.json" with { type: "json" };

const ROOT = path.join(import.meta.dirname, "..", "..", "..");

/** The anchor that GitHub gives a heading. */
function anchor(heading: string): string {
  return heading
    .replaceAll("`", "")
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\p{M}_ -]/gu, "")
    .replaceAll(" ", "-");
}

/** The anchors of the headings of a page, without what looks like one in a block of code. */
function anchors(page: string): string[] {
  const text = page.replace(/^ *(`{3,}).*\n[\s\S]*?^ *\1$/gm, "");
  return [...text.matchAll(/^#+ (.*)$/gm)].map(([, heading = ""]) => anchor(heading));
}

/** What is wrong with a README, for a release of `version`. */
function problems(readme: string, version: string): string[] {
  const found: string[] = [];
  const links = [
    ...readme.matchAll(/([\w.-]+\/[\w.-]+)\/(?:blob|tree)\/([^/\s)]+)\/([^#\s)]+)(?:#([^\s)]+))?/g),
  ];
  if (links.length === 0) {
    found.push("no link to a file at a tag");
  }
  for (const [link, repository, tag, file = "", heading] of links) {
    if (repository !== "ferrocup/ferrocup") {
      found.push(`${link} is in another repository`);
    }
    if (tag !== `v${version}`) {
      found.push(`${link} is not at the tag v${version}`);
    }
    const page = path.join(ROOT, file);
    if (!existsSync(page)) {
      found.push(`${file} is not in the repository`);
    } else if (heading !== undefined && !anchors(readFileSync(page, "utf8")).includes(heading)) {
      found.push(`${file} has no heading for #${heading}`);
    }
  }
  const examples = [...readme.matchAll(/ferrocup-version = "([^"]*)"/g)];
  if (examples.length === 0) {
    found.push("no example of a ferrocup-version");
  }
  for (const [example, named] of examples) {
    if (named !== version) {
      found.push(`${example} is not the version ${version}`);
    }
  }
  return found;
}

const README = readFileSync(path.join(import.meta.dirname, "..", "README.md"), "utf8");

// Another test holds the version of the manifest to the one of the root Cargo.toml.
test("the README names this version, and pages of the guide that are there", () => {
  assert.deepEqual(problems(README, manifest.version), []);
});

test("each thing that a README can get wrong is found", () => {
  const { version } = manifest;
  const changed = (from: string | RegExp, to: string) => {
    assert.notEqual(README.replace(from, to), README, String(from));
    return problems(README.replace(from, to), version);
  };
  // Every link, and the example.
  assert.ok(problems(README, "9.8.7").length > 1);
  assert.match(changed(`/blob/v${version}/`, "/blob/v9.8.7/")[0] ?? "", /is not at the tag/);
  assert.match(changed("ferrocup/blob", "other/blob")[0] ?? "", /is in another repository/);
  assert.match(changed(`/blob/v${version}/`, "/blob/main/")[0] ?? "", /is not at the tag/);
  assert.match(
    changed(`version = "${version}"`, 'version = "9.8.7"')[0] ?? "",
    /is not the version/,
  );
  assert.match(changed("guide/editor.md", "guide/editors.md")[0] ?? "", /is not in the repository/);
  assert.match(changed("#when-something", "#if-something")[0] ?? "", /has no heading/);
  assert.deepEqual(changed(/\/blob\//g, "/"), ["no link to a file at a tag"]);
  assert.deepEqual(changed("ferrocup-version = ", ""), ["no example of a ferrocup-version"]);
});
