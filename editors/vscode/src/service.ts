// Which server runs: the one of the path that is set, once a file that Ferrocup handles is open.

/** What the service needs of a server. */
export interface Running {
  start(): void;
  /** Done once the server has ended. */
  stop(): Promise<void>;
}

export interface ServiceOptions<S extends Running> {
  readonly create: (path: string) => S;
  /** Whether a file that Ferrocup handles is open. */
  readonly isHandledFileOpen: () => boolean;
}

export class Service<S extends Running> {
  readonly #options: ServiceOptions<S>;
  #path: string | undefined;
  #server: S | undefined;
  /** Every stop there was. No server is started before it is done, so that two never run at once. */
  #stopped: Promise<void> = Promise.resolve();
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
      this.#server = this.#options.create(this.#path);
      this.#server.start();
    }
  }
}
