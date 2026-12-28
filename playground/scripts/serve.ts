// Serves `dist/` to this machine alone. A page can't load a module or a Worker from a file.

import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import * as path from "node:path";

const PORT = 4173;
const DIST = path.join(import.meta.dirname, "..", "dist");

const TYPES: Readonly<Record<string, string>> = {
  ".css": "text/css",
  ".html": "text/html",
  ".js": "text/javascript",
  ".txt": "text/plain; charset=utf-8",
  ".wasm": "application/wasm",
};

const server = createServer((request, response) => {
  const pathname = (request.url ?? "/").replace(/\?.*/, "");
  // The page is a flat folder, so a name with a separator is none of its files.
  const name = pathname === "/" ? "index.html" : pathname.slice(1);
  const type = TYPES[path.extname(name)];
  if (type === undefined || !/^[\w.-]+$/.test(name)) {
    response.writeHead(404).end();
    return;
  }
  try {
    const file = readFileSync(path.join(DIST, name));
    response.writeHead(200, { "content-type": type, "cache-control": "no-store" }).end(file);
  } catch {
    response.writeHead(404).end();
  }
});
server.listen(PORT, "127.0.0.1", () => console.log(`http://127.0.0.1:${PORT}/`));
