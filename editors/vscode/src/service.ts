// Which server of a program runs, and when: once a file is open that it is for.

/** A server that stopped by itself this many times is not started again, */
export const STOPS = 5;
/** when all of them were within this time, in milliseconds. */
export const STOPS_TIME = 3 * 60 * 1000;

/** What the service needs of a server. */
export interface Running {
  /** Whether it opens a session or is used. One that failed, or that was stopped, is not. */
  readonly isAlive: boolean;
  start(): void;
  /** The documents that are its own may have changed. */
  refresh(): void;
  /** Done once the server has ended. */
  stop(): Promise<void>;
}

export interface ServiceOptions<S extends Running, P> {
  /** Makes a server, which calls `lost` when it stopped without being asked and has ended. */
  readonly create: (program: P, lost: () => void) => S;
  /** Called when the server stopped too often to be started again. */
  readonly gaveUp: (program: P) => void;
  /** The time, in milliseconds from any fixed point. */
  readonly now: () => number;
  /** Whether a file that the server is for is open. */
  readonly isNeeded: () => boolean;
}

/** `P` is what says which program to start, and how. */
export class Service<S extends Running, P> {
  readonly #options: ServiceOptions<S, P>;
  #program: P | undefined;
  #server: S | undefined;
  /** Every stop there was. No server is started before it is done, so that two never run at once. */
  #stopped: Promise<void> = Promise.resolve();
  /** When the servers of this program stopped by themselves. */
  #losses: number[] = [];
  /** The number of stops that are not done. */
  #stopping = 0;

  constructor(options: ServiceOptions<S, P>) {
    this.#options = options;
  }

  /** Whether a file is open that it is for, and no server opens a session or is used. */
  get isMissing(): boolean {
    return (
      this.#program !== undefined && this.#options.isNeeded() && this.#server?.isAlive !== true
    );
  }

  /** Starts nothing until `use` is called. Called when the settings may have changed. */
  wait(): void {
    this.#program = undefined;
  }

  /** Stops the server there is, and starts `program` instead, when there is one. */
  async use(program: P | undefined): Promise<void> {
    this.#program = program;
    const server = this.#server;
    this.#server = undefined;
    this.#losses = [];
    await this.#end(server);
    this.startIfNeeded();
  }

  /** Tries again after a failure, unless the program is not to run any more. */
  async retry(): Promise<void> {
    if (this.#program !== undefined) {
      await this.use(this.#program);
    }
  }

  /** Stops `server`, when there is one. Done once no server runs. */
  async #end(server: S | undefined): Promise<void> {
    if (server !== undefined) {
      this.#stopping += 1;
      this.#stopped = Promise.all([this.#stopped, server.stop()]).then(() => {
        this.#stopping -= 1;
      });
    }
    await this.#stopped;
  }

  /**
   * Lets go of a server that failed, and starts nothing. The next `update` or `startIfNeeded` then
   * starts another one, as if there had been none.
   */
  async forget(): Promise<void> {
    const server = this.#server;
    if (server !== undefined && !server.isAlive) {
      this.#server = undefined;
      await this.#end(server);
    }
  }

  /** Tells the server that documents are not its own any more. */
  letGo(): void {
    this.#server?.refresh();
  }

  /**
   * Starts the server when it is needed, and stops it when it is not. Called when its documents may
   * have changed. A server that failed stays the one there is, so that only `use` tries again, unless
   * `isNew` says that the program was asked for afresh, or `forget` let go of it.
   */
  async update(isNew = false): Promise<void> {
    const server = this.#server;
    if (isNew && server !== undefined && !server.isAlive) {
      await this.retry();
      return;
    }
    server?.refresh();
    if (server !== undefined && server.isAlive && !this.#options.isNeeded()) {
      this.#server = undefined;
      await this.#end(server);
    }
    this.startIfNeeded();
  }

  /** Starts the server when none runs and one is needed. Called when a document is opened. */
  startIfNeeded(): void {
    if (
      this.#program !== undefined &&
      this.#server === undefined &&
      this.#stopping === 0 &&
      this.#options.isNeeded()
    ) {
      const program = this.#program;
      const server: S = this.#options.create(program, () => this.#lost(server, program));
      this.#server = server;
      server.start();
    }
  }

  #lost(server: S, program: P): void {
    if (server !== this.#server) {
      return;
    }
    const now = this.#options.now();
    this.#losses = [...this.#losses.filter((then) => now - then <= STOPS_TIME), now];
    if (this.#losses.length >= STOPS) {
      // It stays the server there is, so that nothing starts another one but `use`.
      this.#options.gaveUp(program);
      return;
    }
    this.#server = undefined;
    this.startIfNeeded();
  }
}
