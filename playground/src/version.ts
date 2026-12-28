// The version of Ferrocup that a `ferrocup.toml` names.

/**
 * The one form of the line that names the version, whose one group is the version. It is copied from
 * the design document for the configuration, and `ferr` holds each `ferrocup.toml` to it.
 */
export const VERSION_LINE =
  /(?:^|\n)[ \t]*ferrocup-version[ \t]*=[ \t]*"((?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*))"[ \t]*(?:#[^\n]*)?\r?(?:\n|$)/;

/** The version that the text names, or `undefined` when it has no line of the one form. */
export function namedVersion(configuration: string): string | undefined {
  return VERSION_LINE.exec(configuration)?.[1];
}

/** The text with another version in that line, and nothing else changed. */
export function withVersion(configuration: string, version: string): string {
  return configuration.replace(VERSION_LINE, (line, named: string) =>
    // The first quoted text of the line is the version. A comment may hold it again.
    line.replace(`"${named}"`, () => `"${version}"`),
  );
}
