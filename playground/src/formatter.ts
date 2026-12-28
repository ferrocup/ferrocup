// One Worker, one run at a time, and a new Worker when the module can't be used again.

import type { About, Answer, FromWorker, Texts, ToWorker } from "./answer.ts";

/** What is used of a Worker. */
export interface WorkerLike {
  onmessage: ((event: MessageEvent<FromWorker>) => void) | null;
  onerror: ((event: ErrorEvent) => void) | null;
  postMessage(message: ToWorker): void;
  terminate(): void;
}

export interface Hooks {
  /** Makes a Worker that was not sent anything yet. */
  start(): WorkerLike;
  /** The first Worker is ready. It is called once. */
  onReady(about: About): void;
  /** The answer to the texts that were sent last. */
  onAnswer(answer: Answer): void;
}

/** The most milliseconds that one run may take. */
export const TIME_LIMIT = 10_000;

export class Formatter {
  readonly #module: WebAssembly.Module;
  readonly #hooks: Hooks;
  #worker: WorkerLike | undefined;
  #isReady = false;
  #wasReady = false;
  #isRunning = false;
  /** The newest texts that no Worker has yet. */
  #waiting: Texts | undefined;
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor(module: WebAssembly.Module, hooks: Hooks) {
    this.#module = module;
    this.#hooks = hooks;
    this.#start();
  }

  /** Formats these texts, in the place of any that still wait. */
  format(texts: Texts): void {
    this.#waiting = texts;
    if (this.#worker === undefined) {
      this.#start();
    }
    this.#next();
  }

  #start(): void {
    const worker = this.#hooks.start();
    this.#worker = worker;
    this.#isReady = false;
    worker.onmessage = ({ data }) => {
      if (data.kind === "ready") {
        this.#isReady = true;
        if (!this.#wasReady) {
          this.#wasReady = true;
          this.#hooks.onReady({ version: data.version, configuration: data.configuration });
        }
        this.#next();
      } else {
        this.#finish(data.answer, data.isBroken);
      }
    };
    // The Worker could not be loaded, or failed outside of a run of the module.
    worker.onerror = (event) => {
      this.#waiting = undefined;
      const text = event.message || "the browser could not start the formatter";
      this.#finish({ kind: "failed", text }, true);
    };
    worker.postMessage({ kind: "module", module: this.#module });
  }

  #next(): void {
    const texts = this.#waiting;
    if (!this.#isReady || this.#isRunning || texts === undefined) {
      return;
    }
    this.#waiting = undefined;
    this.#isRunning = true;
    this.#timer = setTimeout(() => this.#finish({ kind: "tooSlow" }, true), TIME_LIMIT);
    this.#worker?.postMessage({ kind: "format", ...texts });
  }

  #finish(answer: Answer, isBroken: boolean): void {
    clearTimeout(this.#timer);
    this.#isRunning = false;
    if (isBroken && this.#worker !== undefined) {
      // A message that it sent before may still be on its way.
      this.#worker.onmessage = null;
      this.#worker.onerror = null;
      this.#worker.terminate();
      this.#worker = undefined;
      this.#isReady = false;
    }
    if (this.#waiting === undefined) {
      this.#hooks.onAnswer(answer);
    } else if (this.#worker === undefined) {
      // Its first message brings on the texts that wait.
      this.#start();
    } else {
      this.#next();
    }
  }
}
