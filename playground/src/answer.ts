// What the page shows for a text, and what it and the Worker say to each other.

export interface Texts {
  /** The text of the Java file. */
  readonly java: string;
  /** The text of the `ferrocup.toml`. */
  readonly configuration: string;
}

export type Answer =
  /** `text` is all of the new text. */
  | { readonly kind: "formatted"; readonly text: string }
  /** The text is left as it is, and `text` is the diagnostics that say why. */
  | { readonly kind: "reported"; readonly text: string }
  /** The `ferrocup.toml` leaves the file out. */
  | { readonly kind: "leftOut" }
  /** The code needs more stack than this browser gives. */
  | { readonly kind: "tooDeep" }
  /** The run took too long, and was ended. */
  | { readonly kind: "tooSlow" }
  /** Ferrocup itself failed, and `text` says how. */
  | { readonly kind: "failed"; readonly text: string };

/** What the module says of itself. */
export interface About {
  readonly version: string;
  /** The `ferrocup.toml` that the page starts with. */
  readonly configuration: string;
}

export type ToWorker =
  /** The first message, once. */
  | { readonly kind: "module"; readonly module: WebAssembly.Module }
  | ({ readonly kind: "format" } & Texts);

export type FromWorker =
  /** The answer to the first message. */
  | ({ readonly kind: "ready" } & About)
  /** When `isBroken`, the module was stopped part way and must not be called again. */
  | { readonly kind: "answer"; readonly answer: Answer; readonly isBroken: boolean };
