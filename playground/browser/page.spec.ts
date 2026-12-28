// The built page in each browser.

import { type Page, expect, test } from "@playwright/test";

import { fromFragment, toFragment } from "../src/link.ts";
import { isStackOverflow } from "../src/run.ts";
import { NESTED } from "../test/nested.ts";

const java = (page: Page) => page.locator("#java");
const configuration = (page: Page) => page.locator("#configuration");
const result = (page: Page) => page.locator("#result");
const status = (page: Page) => page.locator("#status");
const notice = (page: Page) => page.locator("#notice");

/** Every address that the pages of a test asked for, and every error they had, for the test to look at in the end. */
const seen: { requests: string[]; errors: string[] } = { requests: [], errors: [] };

test.beforeEach(({ context }) => {
  seen.requests = [];
  seen.errors = [];
  context.on("request", (request) => seen.requests.push(request.url()));
  context.on("weberror", (error) => seen.errors.push(String(error.error())));
  context.on("console", (message) => {
    if (message.type() === "error") {
      seen.errors.push(message.text());
    }
  });
});

test.afterEach(({ baseURL }) => {
  expect(seen.errors).toEqual([]);
  // The page loads its own files and nothing else, and no text is in an address.
  const files = seen.requests.map((url) => url.split("#")[0]?.replace(baseURL ?? "", ""));
  expect(new Set(files)).toEqual(
    new Set(["", "page.js", "style.css", "worker.js", "ferrocup_wasm_bg.wasm"]),
  );
});

test("the page starts with an example that is formatted", async ({ page }) => {
  await page.goto("");
  await expect(status(page)).toHaveText("Formatted.");
  await expect(result(page)).toContainText('greetings.add("Hello, " + name + "!");');
  await expect(page.locator("#version")).toHaveText(/^\d+\.\d+\.\d+$/);
  await expect(page.locator("#use-version")).toBeHidden();
});

test("what a person types is formatted with the configuration beside it", async ({ page }) => {
  await page.goto("");
  await java(page).fill("class A{int a;}");
  await expect(result(page)).toHaveText("class A {\n  int a;\n}\n", { useInnerText: false });
  const text = await configuration(page).inputValue();
  await configuration(page).fill(`${text}[formatter]\nindent-width = 8\n`);
  await expect(result(page)).toContainText("        int a;");
});

test("a mistake is reported, in the code and in the configuration", async ({ page }) => {
  await page.goto("");
  await java(page).fill("class A {\n  int = 1;\n}\n");
  await expect(status(page)).toHaveText("Not formatted:");
  await expect(result(page)).toContainText("Playground.java:2:6: error: expected a name");
  await configuration(page).fill("java-version = 1\n");
  await expect(result(page)).toContainText("ferrocup.toml:1:");
});

test("text that looks like HTML is shown as text", async ({ page }) => {
  await page.goto("");
  await java(page).fill('class A{String a="<img src=x onerror=alert(1)>";}');
  await expect(result(page)).toContainText('"<img src=x onerror=alert(1)>"');
  await expect(page.locator("img")).toHaveCount(0);
});

test("another version is an error, which a button puts right", async ({ page }) => {
  await page.goto("");
  await configuration(page).fill('java-version = 21\nferrocup-version = "999.0.0"\n');
  await expect(result(page)).toContainText("this file is for Ferrocup `999.0.0`");
  await page.locator("#use-version").click();
  await expect(status(page)).toHaveText("Formatted.");
  await expect(configuration(page)).toHaveValue(/^java-version = 21\nferrocup-version = "(?!999)/);
  await expect(page.locator("#use-version")).toBeHidden();
});

test("a link opens the same code and configuration", async ({ page, context }) => {
  await page.goto("");
  await java(page).fill("class Linked{}");
  const text = `# why\n${await configuration(page).inputValue()}`;
  await configuration(page).fill(text);
  await expect(result(page)).toHaveText("class Linked {}\n");
  await page.locator("#make-link").click();
  const link = page.locator("#link");
  await expect(link).toBeVisible();
  await expect(page.locator("#link-status")).toContainText("can read the code");
  const address = await link.inputValue();
  expect(await fromFragment(new URL(address).hash.slice(1))).toEqual({
    java: "class Linked{}",
    configuration: text,
  });
  // The address of the page itself does not hold the code.
  expect(new URL(page.url()).hash).toBe("");

  const other = await context.newPage();
  await other.goto(address);
  await expect(java(other)).toHaveValue("class Linked{}");
  await expect(configuration(other)).toHaveValue(text);
  await expect(result(other)).toHaveText("class Linked {}\n");
  await expect(notice(other)).toBeEmpty();

  // It is the link of the texts as they were.
  await java(page).fill("class Other{}");
  await expect(link).toBeHidden();
});

test("a link that is asked for right after typing stays", async ({ page }) => {
  await page.goto("");
  await expect(status(page)).toHaveText("Formatted.");
  await java(page).fill("class Quick{}");
  // In the page itself, so that the click surely comes within the pause after typing.
  await page.evaluate(() => {
    const field = document.querySelector<HTMLTextAreaElement>("#java");
    field?.dispatchEvent(new Event("input"));
    document.querySelector<HTMLButtonElement>("#make-link")?.click();
  });
  await expect(result(page)).toHaveText("class Quick {}\n");
  // Longer than the pause.
  await page.waitForTimeout(500);
  await expect(page.locator("#link")).toBeVisible();
  await expect(page.locator("#link-status")).toContainText("can read the code");
});

test("a link of another version says so, and is formatted", async ({ page }) => {
  const fragment = await toFragment({
    java: "class A{}",
    configuration: 'java-version = 21\nferrocup-version = "999.0.0"\n',
  });
  await page.goto(`#${fragment}`);
  await expect(notice(page)).toContainText("made with Ferrocup 999.0.0");
  await expect(result(page)).toHaveText("class A {}\n");
});

test("a link that can't be read leaves the page as it starts", async ({ page }) => {
  await page.goto("#1.broken");
  await expect(notice(page)).toContainText("can't be read");
  await expect(status(page)).toHaveText("Formatted.");
  await expect(java(page)).toHaveValue(/class Example/);
});

test("code that is too long for a link gets none", async ({ page }) => {
  await page.goto("");
  // Text that no compression makes much smaller.
  const numbers = Array.from({ length: 9_000 }, (_, i) => Math.imul(i + 1, 0x9e3779b1) >>> 0);
  await java(page).fill(`// ${numbers.join("")}\n`);
  await page.locator("#make-link").click();
  await expect(page.locator("#link-status")).toContainText("too long for a link");
  await expect(page.locator("#link")).toBeHidden();
});

test("code nested to the limit never breaks the page", async ({ page }) => {
  // 24 texts, each with one between, and a pause after each.
  test.setTimeout(120_000);
  await page.goto("");
  for (const [name, nested] of Object.entries(NESTED)) {
    for (const levels of [30, 300, 1_000]) {
      await java(page).fill("class Between{}");
      await expect(result(page)).toHaveText("class Between {}\n");
      await java(page).fill(nested(levels));
      await expect(result(page)).not.toHaveText("class Between {}\n");
      const answer = await page.locator("body").getAttribute("data-answer");
      // 1,000 levels are past the limit, which is found only where the stack holds that far.
      const allowed = levels === 1_000 ? ["reported", "tooDeep"] : ["formatted", "tooDeep"];
      expect(allowed, `${levels} levels of ${name}: ${await result(page).textContent()}`).toContain(
        answer,
      );
      if (levels === 30) {
        // Deeper than the deepest file of the corpus, whose tree has 31 levels.
        expect(answer, name).toBe("formatted");
      }
    }
  }
});

// 992 levels overflow the stack of some browsers and not of others, so a stack that is surely too small
// is made by hand: the exception is the browser's own.
test("the exception of a full stack is known in this browser", async ({ page }) => {
  await page.goto("");
  await expect(status(page)).toHaveText("Formatted.");
  const { name, message } = await page.evaluate(() => {
    const recurse = (): number => 1 + recurse();
    try {
      return { name: "", message: String(recurse()) };
    } catch (error) {
      const { name, message } = error as Error;
      return { name, message };
    }
  });
  expect(isStackOverflow(Object.assign(new Error(message), { name })), `${name}: ${message}`).toBe(
    true,
  );
});
