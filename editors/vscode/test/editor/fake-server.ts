// A language server that fails in the ways the tests ask for. It is a script of its own, which `ferr`'s
// place in the settings then names, or an installed copy. `plan.json` beside it says how it fails, and may change while it runs.

/** The version that the fake server is installed as. */
export const FAKE_VERSION = "9.9.9";

/** The text of the script, for the Node at a path. */
export const fakeServer = (node: string): string => `#!${node}
const fs = require("node:fs");
const path = require("node:path");

const starts = path.join(__dirname, "starts");
const plan = () => JSON.parse(fs.readFileSync(path.join(__dirname, "plan.json"), "utf8"));
const send = (message) => {
  const body = JSON.stringify({ jsonrpc: "2.0", ...message });
  fs.writeSync(1, "Content-Length: " + Buffer.byteLength(body) + "\\r\\n\\r\\n" + body);
};

fs.appendFileSync(starts, process.pid + "\\n");
const count = fs.readFileSync(starts, "utf8").trim().split("\\n").length;

function handle({ id, method, params }) {
  fs.appendFileSync(path.join(__dirname, "heard-" + process.pid), [method, params?.textDocument?.uri].join(" ").trim() + "\\n");
  if (method === "initialize") {
    const options = JSON.stringify(params.initializationOptions) ?? "none";
    fs.writeFileSync(path.join(__dirname, "options"), options);
    const capabilities = {
      textDocumentSync: { openClose: true, change: 2 },
      documentFormattingProvider: true,
      experimental: { protocolVersion: plan().version ?? 1 },
    };
    send({ id, result: { capabilities, serverInfo: { name: "ferrocup", version: "0.0.0" } } });
  } else if (method === "textDocument/formatting") {
    const { error, log, show, insert } = plan();
    const start = { line: 0, character: 0 };
    const edits = insert ? [{ range: { start, end: start }, newText: insert }] : [];
    if (log) {
      send({ method: "window/logMessage", params: { type: 1, message: log } });
    }
    if (show) {
      send({ method: "window/showMessage", params: { type: 1, message: show } });
    }
    send(error ? { id, error: { code: error, message: "the fake error " + error } } : { id, result: edits });
  } else if (method === "initialized" && count <= (plan().crashes ?? 0)) {
    process.exit(101);
  } else if (method === "exit") {
    process.exit(0);
  } else if (id !== undefined) {
    send({ id, result: null });
  }
}

let input = Buffer.alloc(0);
process.stdin.on("data", (data) => {
  input = Buffer.concat([input, data]);
  for (;;) {
    const end = input.indexOf("\\r\\n\\r\\n");
    const length = Number(/Content-Length: (\\d+)/.exec(input.subarray(0, end).toString())?.[1]);
    if (end === -1 || input.length < end + 4 + length) {
      return;
    }
    const body = input.subarray(end + 4, end + 4 + length).toString();
    input = input.subarray(end + 4 + length);
    handle(JSON.parse(body));
  }
});
process.stdin.on("end", () => process.exit(1));
`;

/** A `ferr` whose run that writes files takes long, and that says in a file when it is interrupted. */
export const slowFerr = (node: string): string => `#!${node}
const fs = require("node:fs");
const path = require("node:path");
const args = process.argv.slice(2);
const at = (name) => path.join(__dirname, name);
if (args.includes("--check")) {
  console.log("X.java");
  process.exitCode = 2;
} else if (args[0] === "fmt") {
  process.on("SIGINT", () => {
    fs.writeFileSync(at("interrupted"), "");
    process.exit(5);
  });
  fs.writeFileSync(at("started"), "");
  setTimeout(() => {}, 60000);
}
`;
