// One server, from its start to its end: when it is used, and when it is stopped. The language client
// speaks the protocol, and calls the functions here at each step.

import type { Process } from "./launch.ts";
import { endText } from "./messages.ts";
import { type Reported, isSupported, reported } from "./protocol.ts";

/** How long a program has to answer `initialize`, in milliseconds. */
export const OPENING_LIMIT = 10_000;
/** How long a server has to end by itself once it was told to, in milliseconds. */
export const ENDING_LIMIT = 2_000;

/** What a server needs of the language client. */
export interface Client {
  start(): Promise<void>;
  /** Sends the shutdown and the exit, when the client is running. It starts nothing. */
  stop(): Promise<void>;
  /** The documents that are the server's own may have changed. */
  refresh(): void;
}

/** Why a server is not used. It is not started again by itself. */
export type Problem =
  /** The program did not start. `error` is what `launch` failed with. */
  | { readonly kind: "notLaunched"; readonly error: unknown }
  /**
   * The program did not open a session as `ferr lsp` does. `endedItself` says, once the program has
   * ended, whether it did so before it was told to.
   */
  | { readonly kind: "noAnswer"; readonly endedItself: Promise<boolean> }
  /** The extension does not work with what the server reported. */
  | { readonly kind: "protocol"; readonly reported: Reported };

/** What the language client calls. */
export interface Steps {
  /** Starts the program. */
  launch(): Promise<Process>;
  /** The program answered `initialize` with this, and has been sent nothing since. */
  opened(answer: unknown): void;
  /** The exchange that opens a session failed. */
  notOpened(error: unknown): void;
  /** What the program wrote can't be read, or nothing can be written to it. */
  broken(error: Error): void;
  /** The program closed its streams. */
  closed(): void;
}

export interface ServerOptions {
  /**
   * Starts the program. What must be done before each start is done here. When that takes a while,
   * `isWanted` says at its end whether the program is still to be started.
   */
  readonly launch: (isWanted: () => boolean) => Promise<Process>;
  readonly connect: (steps: Steps) => Client;
  /** Called when the server is not used, unless it was stopped. */
  readonly failed: (problem: Problem) => void;
  /** Called when the server is used from now on. */
  readonly opened?: () => void;
  /** Called when a server that was in use stopped without being asked, once its program has ended. */
  readonly lost: () => void;
  readonly info: (text: string) => void;
  readonly error: (text: string) => void;
}

export class Server {
  readonly #options: ServerOptions;
  readonly #client: Client;
  #process: Process | undefined;
  /** The start that is on its way, or was. */
  #launching: Promise<Process> | undefined;
  #timer: NodeJS.Timeout | undefined;
  /** A server that is `refused` runs until it was told to stop. One that is `over` needs no telling. */
  #state: "opening" | "used" | "refused" | "over" = "opening";
  #end: Promise<void> | undefined;

  constructor(options: ServerOptions) {
    this.#options = options;
    this.#client = options.connect({
      launch: () => {
        this.#launching = this.#launch();
        return this.#launching;
      },
      opened: (answer) => this.#opened(answer),
      notOpened: (error) => this.#notOpened(error),
      broken: (error) => this.#broken(error),
      closed: () => this.#closed(),
    });
  }

  /** Whether documents and requests may be sent to the server. */
  get isUsed(): boolean {
    return this.#state === "used";
  }

  /** Whether it opens a session or is used. One that failed, or that was stopped, is not. */
  get isAlive(): boolean {
    return this.#state === "opening" || this.#state === "used";
  }

  /** The documents that are the server's own may have changed. */
  refresh(): void {
    if (this.isUsed) {
      this.#client.refresh();
    }
  }

  start(): void {
    // Each way to fail was told of where it happened.
    this.#client.start().catch(() => {});
  }

  /** Ends the server. Done once the program has ended. */
  stop(): Promise<void> {
    this.#end ??= this.#stop();
    return this.#end;
  }

  async #stop(): Promise<void> {
    const state = this.#state;
    this.#over();
    if (state === "opening") {
      // It holds no document yet, and a client that is starting can't be stopped.
      this.#process?.kill();
    } else if (state !== "over") {
      try {
        await this.#client.stop();
      } catch (error) {
        this.#options.error(`The server did not stop as asked: ${reasonOf(error)}`);
      }
    }
    // A program that starts now is ended right away, and is waited for too.
    await this.#launching?.catch(() => {});
    await this.#ended();
  }

  #kill(): void {
    this.#process?.kill();
    void this.#ended();
  }

  /** Waits for the program to end, and ends it when it takes too long. */
  async #ended(): Promise<void> {
    const child = this.#process;
    if (child === undefined || child.exitCode !== null || child.signalCode !== null) {
      return;
    }
    await new Promise<void>((resolve) => {
      const timer = setTimeout(() => child.kill("SIGKILL"), ENDING_LIMIT);
      child.once("exit", () => {
        clearTimeout(timer);
        resolve();
      });
    });
  }

  /** A method's narrowing would not see that a stop came while it waited, so this is a getter. */
  get #isOver(): boolean {
    return this.#state === "over";
  }

  #over(): void {
    this.#state = "over";
    clearTimeout(this.#timer);
  }

  async #launch(): Promise<Process> {
    const { launch, failed, info } = this.#options;
    let child: Process;
    try {
      child = await launch(() => !this.#isOver);
    } catch (error) {
      if (!this.#isOver) {
        this.#over();
        failed({ kind: "notLaunched", error });
      }
      throw error;
    }
    this.#process = child;
    child.once("exit", (code, signal) =>
      info(`The server, process ${child.pid}, ${endText(code, signal)}`),
    );
    if (this.#isOver) {
      this.#kill();
      throw new Error("The server was stopped while it was started.");
    }
    info(`Started "${child.spawnfile}" lsp, process ${child.pid}`);
    this.#timer = setTimeout(
      () => this.#notOpened(`no answer in ${OPENING_LIMIT / 1000} seconds`, true),
      OPENING_LIMIT,
    );
    return child;
  }

  #opened(answer: unknown): void {
    if (this.#state !== "opening") {
      return;
    }
    clearTimeout(this.#timer);
    const { failed, info } = this.#options;
    const server = reported(answer);
    if (isSupported(server)) {
      this.#state = "used";
      const name = server.ferr === undefined ? "another program" : `ferr ${server.ferr}`;
      info(`The server is ${name}, and speaks protocol version ${server.protocolVersion}`);
      this.#options.opened?.();
      return;
    }
    this.#state = "refused";
    failed({ kind: "protocol", reported: server });
    void this.stop();
  }

  #notOpened(error: unknown, isLate = false): void {
    if (this.#state === "used") {
      // The client could not finish after a good answer. It has given the server up, and says no more.
      // The program often ended right after it answered, and the client may see that before `closed`.
      this.#options.error(`The client could not use the server: ${reasonOf(error)}`);
      this.#process?.kill();
      this.#lose();
      return;
    }
    if (this.#state !== "opening") {
      return;
    }
    this.#over();
    this.#options.error(`The opening exchange failed: ${reasonOf(error)}`);
    this.#process?.kill();
    const endedItself = this.#ended().then(() => {
      const { exitCode = null, signalCode = null } = this.#process ?? {};
      // A signal that is not one of `#kill` and `#ended` was there before them.
      const isOther = signalCode !== null && !["SIGTERM", "SIGKILL"].includes(signalCode);
      return !isLate && (exitCode !== null || isOther);
    });
    this.#options.failed({ kind: "noAnswer", endedItself });
  }

  #broken(error: Error): void {
    if (this.#state !== "over") {
      this.#options.error(`The connection to the server broke: ${error.message}`);
      // Its streams then close, so what follows is the same for every way a server is lost.
      this.#kill();
    }
  }

  #closed(): void {
    if (this.#state === "opening") {
      this.#notOpened("the program ended");
    } else if (this.#state === "used") {
      this.#lose();
    } else {
      this.#over();
    }
  }

  #lose(): void {
    this.#over();
    this.#options.error("The server stopped without being asked");
    // A program can close its streams and still run, and there are never two.
    void this.#ended().then(() => this.#options.lost());
  }
}

export function reasonOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
