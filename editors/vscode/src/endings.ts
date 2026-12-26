// The line endings of the edits that VS Code is handed. A document of VS Code has one line ending, LF or
// CRLF, and the server writes the configured one into its edits.

/** The line endings that a document of VS Code can have. */
export type DocumentEnding = "\n" | "\r\n";

/** What is read of an edit. */
export interface Edit {
  /** The text that the edit replaces. */
  readonly oldText: string;
  readonly newText: string;
}

export interface Endings<E> {
  /** The edits that still change something, with the document's line ending in each new text. */
  readonly edits: E[];
  /** The line ending that the document is to have instead of its own, if any. */
  readonly ending?: DocumentEnding;
}

const ENDING = /\r\n|\r|\n/;

/**
 * Fits the edits of one answer to a document whose line ending is `own`. `isWhole` says whether the whole
 * document was formatted. Only then can its line ending change, because a document has just the one.
 */
export function fitEndings<E extends Edit>(
  edits: readonly E[],
  own: DocumentEnding,
  isWhole: boolean,
): Endings<E> {
  // The server writes every line ending as the configured one, so the first one names it.
  const configured = edits.map(({ newText }) => ENDING.exec(newText)?.[0]).find(Boolean);
  const fitted = edits
    .map((edit) => ({ ...edit, newText: edit.newText.replace(/\r\n|\r|\n/g, own) }))
    .filter(({ oldText, newText }) => oldText !== newText);
  // VS Code has no document whose lines end with a carriage return alone.
  const isPossible = configured === "\n" || configured === "\r\n";
  return {
    edits: fitted,
    ...(isWhole && isPossible && configured !== own && { ending: configured }),
  };
}
