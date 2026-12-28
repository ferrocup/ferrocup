// The page: what a person types goes to the formatter, and what comes back is shown.

import type { About, Answer, Texts } from "./answer.ts";
import { Formatter } from "./formatter.ts";
import { LONGEST_LINK, fromFragment, toFragment } from "./link.ts";
import { namedVersion, withVersion } from "./version.ts";

/** How long the page waits after a key, in milliseconds, before it formats. */
const PAUSE = 200;

const EXAMPLE = `import java.util.List;
import java.util.ArrayList;

class Example{
  /** Greets everyone. @param names who to greet */
  static List<String> greet(List<String> names){
    var greetings=new ArrayList<String>();
    for(String name:names) greetings.add("Hello, "+name+"!");
    return greetings;
  }
}
`;

function element<T extends HTMLElement>(id: string, type: new () => T): T {
  const found = document.getElementById(id);
  if (!(found instanceof type)) {
    throw new Error(`the page has no ${type.name} \`${id}\``);
  }
  return found;
}

const java = element("java", HTMLTextAreaElement);
const configuration = element("configuration", HTMLTextAreaElement);
const result = element("result", HTMLPreElement);
const status = element("status", HTMLParagraphElement);
const notice = element("notice", HTMLParagraphElement);
const useVersion = element("use-version", HTMLButtonElement);
const makeLink = element("make-link", HTMLButtonElement);
const link = element("link", HTMLInputElement);
const linkStatus = element("link-status", HTMLParagraphElement);

function show(answer: Answer): void {
  const [words, text] = wordsFor(answer);
  document.body.dataset["answer"] = answer.kind;
  status.textContent = words;
  result.textContent = text;
}

/** What the page says of an answer, and the text that it shows with it. */
function wordsFor(answer: Answer): readonly [string, string] {
  switch (answer.kind) {
    case "formatted":
      return ["Formatted.", answer.text];
    case "reported":
      return ["Not formatted:", answer.text];
    case "leftOut":
      return ["Not formatted: the configuration leaves out Playground.java.", ""];
    case "tooDeep":
      return [
        "Not formatted: the code is nested too deeply for this browser. `ferr` may format it.",
        "",
      ];
    case "tooSlow":
      return ["Not formatted: it took too long, and was stopped.", ""];
    case "failed":
      return [
        "Ferrocup failed. This is a bug in Ferrocup, and not a problem of the code:",
        answer.text,
      ];
  }
}

const texts = (): Texts => ({ java: java.value, configuration: configuration.value });

function connect(formatter: Formatter, about: About): void {
  let timer: ReturnType<typeof setTimeout> | undefined;

  function changed(): void {
    clearTimeout(timer);
    timer = undefined;
    const named = namedVersion(configuration.value);
    useVersion.hidden = named === undefined || named === about.version;
    // It was made from other texts.
    link.hidden = true;
    linkStatus.textContent = "";
    formatter.format(texts());
  }

  function typed(): void {
    clearTimeout(timer);
    timer = setTimeout(changed, PAUSE);
  }

  /** Shows what the address of the page holds, or leaves the page as it is when it holds nothing. */
  async function open(): Promise<void> {
    const fragment = location.hash.slice(1);
    if (fragment === "") {
      return;
    }
    const linked = await fromFragment(fragment);
    if (location.hash.slice(1) !== fragment) {
      return;
    }
    if (linked === undefined) {
      notice.textContent = "The link can't be read. It may have been cut short.";
      return;
    }
    const named = namedVersion(linked.configuration);
    java.value = linked.java;
    configuration.value = withVersion(linked.configuration, about.version);
    notice.textContent =
      named === undefined || named === about.version
        ? ""
        : `This link was made with Ferrocup ${named}, and this page runs ${about.version}. The result may differ from the one that was meant.`;
    changed();
  }

  async function copyLink(): Promise<void> {
    if (timer !== undefined) {
      // At the end of the pause after typing, the link would be taken for one of older texts.
      changed();
    }
    const wanted = texts();
    const address = new URL(location.href);
    address.hash = await toFragment(wanted);
    if (java.value !== wanted.java || configuration.value !== wanted.configuration) {
      return;
    }
    if (address.href.length > LONGEST_LINK) {
      linkStatus.textContent = "The code is too long for a link. Put it into the issue as text.";
      return;
    }
    link.value = address.href;
    link.hidden = false;
    try {
      await navigator.clipboard.writeText(address.href);
      linkStatus.textContent = "Copied. Whoever has the link can read the code.";
    } catch {
      link.select();
      linkStatus.textContent = "Copy the link. Whoever has it can read the code.";
    }
  }

  java.addEventListener("input", typed);
  configuration.addEventListener("input", typed);
  useVersion.addEventListener("click", () => {
    configuration.value = withVersion(configuration.value, about.version);
    changed();
  });
  makeLink.addEventListener("click", () => void copyLink());
  window.addEventListener("hashchange", () => void open());

  element("version", HTMLSpanElement).textContent = about.version;
  useVersion.textContent = `Use version ${about.version}`;
  java.value = EXAMPLE;
  configuration.value = about.configuration;
  for (const control of [java, configuration, makeLink]) {
    control.disabled = false;
  }
  changed();
  void open();
}

async function main(): Promise<void> {
  const response = await fetch(new URL("ferrocup_wasm_bg.wasm", document.baseURI));
  if (!response.ok) {
    throw new Error(`the formatter could not be loaded: ${response.status}`);
  }
  const module = await WebAssembly.compile(await response.arrayBuffer());
  const formatter: Formatter = new Formatter(module, {
    start: () => new Worker(new URL("worker.js", document.baseURI), { type: "module" }),
    onReady: (about) => connect(formatter, about),
    onAnswer: show,
  });
}

main().catch((error: unknown) => {
  document.body.dataset["answer"] = "failed";
  status.textContent = "The playground could not start in this browser:";
  result.textContent = String(error);
});
