/**
 * The files that a manifest names and that `exists` does not find. VS Code reads a file from
 * `main`, `browser` and `icon`, and from any value under `contributes` that starts with `./` or `../`.
 */
export function missingFiles(manifest: object, exists: (file: string) => boolean): string[] {
  const { main, browser, icon, contributes } = manifest as Readonly<Record<string, unknown>>;
  const named = [main, browser, icon].filter((file) => typeof file === "string");
  const visit = (value: unknown): void => {
    if (typeof value === "string" && /^\.\.?\//.test(value)) {
      named.push(value);
    } else if (typeof value === "object" && value !== null) {
      Object.values(value).forEach(visit);
    }
  };
  visit(contributes);
  return named.filter((file) => !exists(file));
}
