// What VS Code loads. Keep it thin: put a rule that needs no editor in a module that does not import
// `vscode`, with tests.

/** VS Code calls this once, when a Java file is opened or the workspace holds a `ferrocup.toml`. */
export function activate(): void {}
