// Which server runs: the one of the path that is set, once a file that Ferrocup handles is open.

/** A server that stopped by itself this many times is not started again, */
export const STOPS = 5;
/** when all of them were within this time, in milliseconds. */
export const STOPS_TIME = 3 * 60 * 1000;

/** What the service needs of a server. */
export interface Running {
  start(): void;
  /** Done once the server has ended. */
  stop(): Promise<void>;
}

export interface ServiceOptions<S extends Running> {
  /** Makes a server, which calls `lost` when it stopped without being asked and has ended. */
  readonly create: (path: string, lost: () => void) => S;
  /** Called when the server stopped too often to be started again. */
  readonly gaveUp: (path: string) => void;
  /** The time, in milliseconds from any fixed point. */
  readonly now: () => number;
  /** Whether a file that Ferrocup handles is open. */
  readonly isHandledFileOpen: () => boolean;
}

export class Service<S extends Running> {
  readonly #options: ServiceOptions<S>;
  #path: string | undefined;
  #server: S | undefined;
  /** Every stop there was. No server is started before it is done, so that two never run at once. */
  #stopped: Promise<void> = Promise.resolve();
  /** When the servers of this path stopped by themselves. */
  #losses: number[] = [];
  /** The number of stops that are not done. */
  #stopping = 0;

  constructor(options: ServiceOptions<S>) {
    this.#options = options;
  }

  /** Starts nothing until `use` is called. Called when the path may have changed. */
  wait(): void {
    this.#path = undefined;
  }

  /** Stops the server there is, and starts the program at `path` instead, when there is one. */
  async use(path: string | undefined): Promise<void> {
    this.#path = path;
    const server = this.#server;
    this.#server = undefined;
    this.#losses = [];
    if (server !== undefined) {
      this.#stopping += 1;
      this.#stopped = Promise.all([this.#stopped, server.stop()]).then(() => {
        this.#stopping -= 1;
      });
    }
    await this.#stopped;
    this.startIfNeeded();
  }

  /** Starts the server when none runs and one is needed. Called when a document is opened. */
  startIfNeeded(): void {
    if (
      this.#path !== undefined &&
      this.#server === undefined &&
      this.#stopping === 0 &&
      this.#options.isHandledFileOpen()
    ) {
      const path = this.#path;
      const server: S = this.#options.create(path, () => this.#lost(server, path));
      this.#server = server;
      server.start();
    }
  }

  #lost(server: S, path: string): void {
    if (server !== this.#server) {
      return;
    }
    const now = this.#options.now();
    this.#losses = [...this.#losses.filter((then) => now - then <= STOPS_TIME), now];
    if (this.#losses.length >= STOPS) {
      // It stays the server there is, so that nothing starts another one but `use`.
      this.#options.gaveUp(path);
      return;
    }
    this.#server = undefined;
    this.startIfNeeded();
  }
}
