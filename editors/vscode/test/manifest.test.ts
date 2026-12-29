// What package.json declares to VS Code and to the registries.

import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import * as path from "node:path";
import { test } from "node:test";

import manifest from "../package.json" with { type: "json" };
import { missingFiles } from "./manifest-files.ts";

test("the version is the one of the root Cargo.toml", () => {
  const root = path.join(import.meta.dirname, "..", "..", "..");
  const cargo = readFileSync(path.join(root, "Cargo.toml"), "utf8");
  const workspacePackage = cargo.split("[workspace.package]")[1]?.split("\n[")[0];
  const version = workspacePackage?.match(/^version = "([^"]+)"$/m)?.[1];
  assert.ok(version, "the root Cargo.toml has a version");
  assert.equal(manifest.version, version);
});

test("it is Ferrocup's formatter, under both of Ferrocup's licenses", () => {
  const { name, publisher, displayName, license, categories } = manifest;
  // VS Code names an extension by its publisher and its name, and a setting that picks a formatter
  // holds that name.
  assert.deepEqual([publisher, name, displayName], ["ferrocup", "ferrocup", "Ferrocup"]);
  assert.equal(license, "MIT OR Apache-2.0");
  assert.deepEqual(categories, ["Formatters"]);
});

test("the user guide has a section for each setting, with its default", () => {
  const page = readFileSync(
    path.join(import.meta.dirname, "../../../docs/guide/editor.md"),
    "utf8",
  );
  const settings = page.split("\n## Settings\n")[1]?.split("\n## ")[0] ?? "";
  const sections = settings.split("\n### ").slice(1);
  const properties = Object.entries(manifest.contributes.configuration.properties);
  assert.deepEqual(
    sections.map((section) => section.split("\n")[0]),
    properties.map(([name]) => name),
  );
  for (const [index, [name, { default: value }]] of properties.entries()) {
    const shown =
      value === null ? "not set" : value === "" ? "empty" : `\`${JSON.stringify(value)}\``;
    assert.ok(sections[index]?.includes(`\n- **Default:** ${shown}`), name);
  }
});

test("the package is private, so nothing publishes it by accident", () => {
  assert.equal(manifest.private, true);
});

test("the extension runs where the files are, and not in a browser", () => {
  assert.deepEqual(manifest.extensionKind, ["workspace"]);
  assert.ok(!("browser" in manifest));
});

test("it starts for a Java file or a ferrocup.toml, and in a workspace that is not trusted", () => {
  assert.deepEqual(manifest.activationEvents, [
    "onLanguage:java",
    "workspaceContains:**/ferrocup.toml",
  ]);
  assert.equal(manifest.capabilities.untrustedWorkspaces.supported, true);
});

test("the types are those of the oldest VS Code that is supported", () => {
  assert.equal(manifest.engines.vscode, `^${manifest.devDependencies["@types/vscode"]}`);
});

test("what the extension imports is a dependency, because a release looks only there for advisories", () => {
  const source = path.join(import.meta.dirname, "..", "src");
  const imported = new Set<string>();
  for (const file of readdirSync(source, { recursive: true, encoding: "utf8" })) {
    if (!file.endsWith(".ts")) {
      continue;
    }
    const text = readFileSync(path.join(source, file), "utf8");
    for (const [, name = ""] of text.matchAll(
      /\b(?:from|import)\s*\(?\s*"([@./\w-]+(?::[/\w-]+)?)"/g,
    )) {
      // VS Code gives the extension the module `vscode`.
      if (!name.startsWith(".") && !name.startsWith("node:") && name !== "vscode") {
        imported.add(name.split("/", name.startsWith("@") ? 2 : 1).join("/"));
      }
    }
  }
  assert.deepEqual([...imported].sort(), Object.keys(manifest.dependencies).sort());
});

test("the settings are these, and no workspace can set one", () => {
  const { properties } = manifest.contributes.configuration;
  assert.deepEqual(Object.keys(properties), [
    "ferrocup.path",
    "ferrocup.download",
    "ferrocup.workers",
  ]);
  for (const [name, setting] of Object.entries(properties)) {
    assert.equal(setting.scope, "machine", name);
  }
});

test("the extension asks before a download, unless a person chose otherwise", () => {
  const setting = manifest.contributes.configuration.properties["ferrocup.download"];
  assert.deepEqual(setting.enum, ["ask", "always", "never"]);
  assert.equal(setting.enumDescriptions.length, setting.enum.length);
  assert.equal(setting.default, "ask");
});

test("the commands are these, each under the name of the extension", () => {
  assert.deepEqual(
    manifest.contributes.commands.map(({ command, category, title }) => [
      command,
      `${category}: ${title}`,
    ]),
    [
      ["ferrocup.restartServer", "Ferrocup: Restart Server"],
      ["ferrocup.showLog", "Ferrocup: Show Log"],
      ["ferrocup.formatProject", "Ferrocup: Format Project"],
      ["ferrocup.showSettings", "Ferrocup: Show Settings for This File"],
      ["ferrocup.createConfig", "Ferrocup: Create ferrocup.toml"],
    ],
  );
});

test("the user guide's table of commands has each command, and no other", () => {
  const page = readFileSync(
    path.join(import.meta.dirname, "../../../docs/guide/editor.md"),
    "utf8",
  );
  const section = page.split("\n## Commands\n")[1]?.split("\n## ")[0] ?? "";
  assert.deepEqual(
    [...section.matchAll(/^\| \*\*(Ferrocup: [^*]+)\*\*/gm)].map(([, title]) => title).sort(),
    manifest.contributes.commands.map(({ category, title }) => `${category}: ${title}`).sort(),
  );
});

test("nothing that the extension declares names the network", () => {
  // The address of the repository is for the registries, and is not used by the extension.
  const { repository, ...declared } = manifest;
  assert.match(repository.url, /^https:/);
  assert.doesNotMatch(JSON.stringify(declared), /https?:/);
});

test("a file that a manifest names and that is missing is found", () => {
  const files = {
    main: "./dist/extension.cjs",
    icon: "icon.png",
    description: "./not a file",
    contributes: {
      languages: [{ id: "x", configuration: "./language.json", extensions: [".x"] }],
      grammars: { light: "../grammar.json" },
    },
  };
  const all = ["./dist/extension.cjs", "icon.png", "./language.json", "../grammar.json"];
  assert.deepEqual(
    missingFiles(files, () => false),
    all,
  );
  assert.deepEqual(
    missingFiles(files, (file) => file !== "icon.png"),
    ["icon.png"],
  );
});
