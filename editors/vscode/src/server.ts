// One server, from its start to its end: when it is used, and when it is stopped. The language client
// speaks the protocol, and calls the functions here at each step.

import type { Process } from "./launch.ts";
import {
  type Message,
  endText,
  noAnswerMessage,
  pathMessage,
  protocolMessage,
} from "./messages.ts";
import { isSupported, reported } from "./protocol.ts";

/** How long a program has to answer `initialize`, in milliseconds. */
export const OPENING_LIMIT = 10_000;
/** How long a server has to end by itself once it was told to, in milliseconds. */
export const ENDING_LIMIT = 2_000;

/** What a server needs of the language client. */
export interface Client {
  start(): Promise<void>;
  /** Sends the shutdown and the exit, when the client is running. It starts nothing. */
  stop(): Promise<void>;
}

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
  readonly path: string;
  readonly platform: NodeJS.Platform;
  readonly launch: (path: string) => Promise<Process>;
  readonly connect: (steps: Steps) => Client;
  /** Shows a message, once for each cause. */
  readonly tell: (cause: string, message: Message) => void;
  /** Called when a server that was in use stopped without being asked, once its program has ended. */
  readonly lost: () => void;
  readonly info: (text: string) => void;
  readonly error: (text: string) => void;
}

export class Server {
  readonly #options: ServerOptions;
  readonly #client: Client;
  #process: Process | undefined;
  #timer: NodeJS.Timeout | undefined;
  /** A server that is `refused` runs until it was told to stop. One that is `over` needs no telling. */
  #state: "opening" | "used" | "refused" | "over" = "opening";
  #end: Promise<void> | undefined;

  constructor(options: ServerOptions) {
    this.#options = options;
    this.#client = options.connect({
      launch: () => this.#launch(),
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
    const { path, platform, launch, info } = this.#options;
    let child: Process;
    try {
      child = await launch(path);
    } catch (error) {
      if (!this.#isOver) {
        this.#over();
        const problem = { kind: "cannotRun", path, reason: reasonOf(error) } as const;
        this.#tell(`cannotRun ${path}`, pathMessage(problem, platform));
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
    info(`Started "${path}" lsp, process ${child.pid}`);
    this.#timer = setTimeout(
      () => this.#notOpened(`no answer in ${OPENING_LIMIT / 1000} seconds`),
      OPENING_LIMIT,
    );
    return child;
  }

  #opened(answer: unknown): void {
    if (this.#state !== "opening") {
      return;
    }
    clearTimeout(this.#timer);
    const { path, info } = this.#options;
    const server = reported(answer);
    if (isSupported(server)) {
      this.#state = "used";
      const name = server.ferr === undefined ? "another program" : `ferr ${server.ferr}`;
      info(`The server is ${name}, and speaks protocol version ${server.protocolVersion}`);
      return;
    }
    this.#state = "refused";
    const { protocolVersion, ferr } = server;
    this.#tell(`protocol ${path} ${protocolVersion} ${ferr}`, protocolMessage(path, server));
    void this.stop();
  }

  #notOpened(error: unknown): void {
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
    const { path } = this.#options;
    this.#options.error(`The opening exchange failed: ${reasonOf(error)}`);
    this.#tell(`noAnswer ${path}`, noAnswerMessage(path));
    this.#kill();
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

  #tell(cause: string, message: Message): void {
    this.#options.error(message.text);
    this.#options.tell(cause, message);
  }
}

function reasonOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
