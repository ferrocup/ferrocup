import assert from "node:assert/strict";
import { test } from "node:test";

import { cacheDirectory } from "../src/cache.ts";

type Env = Readonly<Record<string, string>>;

test("on Linux it is in the folder that XDG_CACHE_HOME names, or in ~/.cache", () => {
  const linux = (env: Env, home = "/home/a") => cacheDirectory({ platform: "linux", env, home });
  assert.equal(linux({}), "/home/a/.cache/ferrocup");
  assert.equal(linux({ XDG_CACHE_HOME: "/var/a" }), "/var/a/ferrocup");
  assert.equal(linux({ XDG_CACHE_HOME: "/var/a" }, ""), "/var/a/ferrocup");
  for (const passedOver of ["", "cache", "./cache", "~/cache", "$HOME/cache", " /var/a"]) {
    assert.equal(linux({ XDG_CACHE_HOME: passedOver }), "/home/a/.cache/ferrocup", passedOver);
  }
  assert.equal(linux({}, ""), undefined);
  assert.equal(linux({}, "home/a"), undefined);
});

test("on macOS it is in ~/Library/Caches, whatever the variable of Linux says", () => {
  const mac = (env: Env, home = "/Users/a") => cacheDirectory({ platform: "darwin", env, home });
  assert.equal(mac({}), "/Users/a/Library/Caches/ferrocup");
  assert.equal(mac({ XDG_CACHE_HOME: "/var/a" }), "/Users/a/Library/Caches/ferrocup");
  assert.equal(mac({}, ""), undefined);
});

test("on Windows it is in the folder that LOCALAPPDATA names", () => {
  const windows = (env: Env) => cacheDirectory({ platform: "win32", env, home: "C:\\Users\\a" });
  assert.equal(
    windows({ LOCALAPPDATA: "C:\\Users\\a\\AppData\\Local" }),
    "C:\\Users\\a\\AppData\\Local\\ferrocup",
  );
  assert.equal(windows({ LOCALAPPDATA: "\\\\host\\share\\a" }), "\\\\host\\share\\a\\ferrocup");
  for (const none of [
    "",
    "Local",
    "C:Local",
    "\\Local",
    "/Local",
    "\\",
    "\\\\",
    "%USERPROFILE%\\Local",
  ]) {
    assert.equal(windows({ LOCALAPPDATA: none }), undefined, none);
  }
  assert.equal(windows({}), undefined);
});
