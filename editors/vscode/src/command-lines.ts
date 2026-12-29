// Every command line that the extension runs beside `ferr lsp`. A project may name any version of `ferr`,
// so these are a contract, as the design document says: a test of the command line holds `ferr` to them.

/** What stands after the name of the program. */
export const COMMAND_LINES = {
  settings: ["config"],
  version: ["--version"],
} as const;
