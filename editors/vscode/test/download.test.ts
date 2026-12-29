import assert from "node:assert/strict";
import { once } from "node:events";
import type { IncomingMessage, ServerResponse } from "node:http";
import { globalAgent } from "node:https";
import { test } from "node:test";

import names from "../../../tools/stable/release/names.json" with { type: "json" };
import { RELEASES, isAllowed } from "../src/address.ts";
import { type Download, LIMITS, binaryName, download, signatureName } from "../src/download.ts";
import { TARGETS, type Target } from "../src/signature.ts";
import { certificate } from "./certificate.ts";
import { keyPair, signed } from "./release.ts";
import { type TestServer, serve } from "./server.ts";

const pair = keyPair();
const version = "1.2.0";
const target: Target = "x86_64-unknown-linux-musl";
const binary = Buffer.from("a build of ferr\n");
const signature = signed(pair, version, target, binary);

/** A test that waits for a limit shortens it further. */
const limits = { ...LIMITS, idle: 10_000, total: 20_000 };
const impatient = { ...limits, idle: 200 };

const isSignature = (request: IncomingMessage): boolean => request.url?.endsWith(".sig") === true;

/** Answers for the signature as a release does, and leaves the binary to `other`. */
function onlyBinary(
  other: (request: IncomingMessage, response: ServerResponse) => void,
): (request: IncomingMessage, response: ServerResponse) => void {
  return (request, response) =>
    void (isSignature(request) ? response.end(signature) : other(request, response));
}

function get(server: TestServer, more: Partial<Parameters<typeof download>[0]> = {}) {
  return download({ version, target, keys: [pair.pem], source: server.source, limits, ...more });
}

function failed(result: Download, reason: RegExp): void {
  assert.ok(result.kind === "failed", JSON.stringify(result));
  assert.match(result.reason, reason);
}

test("a build that checks is given, with its signature", async () => {
  await using server = await serve((request, response) => {
    response.end(isSignature(request) ? signature : binary);
  });
  assert.deepEqual(await get(server), { kind: "downloaded", binary, signature });
  assert.deepEqual(server.requests.map((request) => request.url).sort(), [
    "/releases/v1.2.0/ferr-x86_64-unknown-linux-musl",
    "/releases/v1.2.0/ferr-x86_64-unknown-linux-musl.sig",
  ]);
});

test("a request says nothing of the person or the project", async () => {
  await using server = await serve((_, response) => void response.end());
  await get(server);
  for (const { method, headers } of server.requests) {
    assert.equal(method, "GET");
    assert.deepEqual(headers, {
      accept: "application/octet-stream",
      "user-agent": "ferrocup-vscode",
      host: new URL(server.origin).host,
      connection: "close",
    });
  }
});

test("only the binary of a Windows target has an ending", () => {
  assert.deepEqual(TARGETS.map(binaryName), [
    "ferr-aarch64-apple-darwin",
    "ferr-aarch64-pc-windows-msvc.exe",
    "ferr-aarch64-unknown-linux-gnu",
    "ferr-aarch64-unknown-linux-musl",
    "ferr-x86_64-apple-darwin",
    "ferr-x86_64-pc-windows-msvc.exe",
    "ferr-x86_64-unknown-linux-gnu",
    "ferr-x86_64-unknown-linux-musl",
  ]);
});

test("what ships takes builds from Ferrocup's repository, over HTTPS alone", () => {
  assert.equal(RELEASES, "https://github.com/ferrocup/ferrocup/releases/download");
  assert.equal(isAllowed(new URL(RELEASES)), true);
  assert.equal(isAllowed(new URL("https://files.example/a?key=b")), true);
  for (const address of ["http://github.com/", "file:///bin/sh", "ftp://a/b", "data:,a"]) {
    assert.equal(isAllowed(new URL(address)), false, address);
  }
});

test("the limits are the ones that were decided", () => {
  assert.deepEqual(LIMITS, { binary: 268435456, signature: 256, idle: 30000, total: 600000 });
});

test("with no key nothing is asked for", async () => {
  await using server = await serve((_, response) => void response.end());
  assert.deepEqual(await get(server, { keys: [] }), { kind: "noKeys" });
  assert.equal(server.requests.length, 0);
});

test("a version that is not three numbers makes no address", async () => {
  await using server = await serve((_, response) => void response.end());
  for (const bad of ["", "1.2", "1.2.0/../../other", "../v1.2.0", "1.2.0?a"]) {
    failed(await get(server, { version: bad }), /three numbers/);
  }
  assert.equal(server.requests.length, 0);
});

test("files that are not the release that was asked for are not given", async () => {
  const wrong: [string, Buffer, Buffer][] = [
    ["another binary", Buffer.from("another program\n"), signature],
    ["another version", binary, signed(pair, "1.2.1", target, binary)],
    ["another target", binary, signed(pair, version, "x86_64-unknown-linux-gnu", binary)],
    ["another key", binary, signed(keyPair(), version, target, binary)],
    ["no signature", binary, Buffer.alloc(0)],
    ["no binary", Buffer.alloc(0), signature],
  ];
  for (const [name, givenBinary, givenSignature] of wrong) {
    await using server = await serve((request, response) => {
      response.end(isSignature(request) ? givenSignature : givenBinary);
    });
    assert.deepEqual(await get(server), { kind: "notARelease" }, name);
  }
});

test("only an answer of 200 is a file", async () => {
  for (const status of [201, 203, 206, 300, 304, 400, 404, 500, 503]) {
    await using server = await serve(
      onlyBinary((_, response) => void response.writeHead(status).end(binary)),
    );
    failed(await get(server), new RegExp(`answered with ${status}`));
  }
});

test("a redirect is followed five times and no more", async () => {
  const redirects = (count: number): Promise<TestServer> =>
    serve(
      onlyBinary((request, response) => {
        const done = Number(new URL(request.url ?? "", "http://a").searchParams.get("done") ?? 0);
        if (done === count) {
          response.end(binary);
          return;
        }
        // Each status that is a redirect. The address is relative, as one may be.
        const status = [301, 302, 303, 307, 308][done % 5] ?? 0;
        response.writeHead(status, { location: `/moved?done=${done + 1}` }).end("not a file");
      }),
    );
  await using five = await redirects(5);
  assert.equal((await get(five)).kind, "downloaded");
  await using six = await redirects(6);
  failed(await get(six), /more than 5 redirects/);
  assert.equal(six.requests.filter((request) => !isSignature(request)).length, 6);
});

test("a redirect to an address that is not allowed is not followed", async () => {
  await using elsewhere = await serve((_, response) => void response.end(binary));
  for (const location of [`${elsewhere.origin}/ferr?key=secret`, "file:///bin/sh", "data:,a"]) {
    await using server = await serve(
      onlyBinary((_, response) => void response.writeHead(302, { location }).end()),
    );
    const result = await get(server);
    failed(result, /not an address that a download may use/);
    assert.doesNotMatch(JSON.stringify(result), /secret/);
  }
  assert.equal(elsewhere.requests.length, 0);
});

test("the first address is held to the same rule", async () => {
  await using server = await serve((_, response) => void response.end(binary));
  const source = { releases: server.source.releases, isAllowed };
  failed(await get(server, { source }), /not an address that a download may use/);
  assert.equal(server.requests.length, 0);
});

test("a redirect that is not an address, or that names none, is a failure", async () => {
  await using bad = await serve(
    onlyBinary((_, response) => void response.writeHead(302, { location: "http://[" }).end()),
  );
  failed(await get(bad), /not an address/);
  await using none = await serve(onlyBinary((_, response) => void response.writeHead(302).end()));
  failed(await get(none), /answered with 302/);
});

test("a name and a password in a redirect are not sent", async () => {
  await using server = await serve(
    onlyBinary((request, response) => {
      if (request.url === "/moved") {
        response.end(binary);
        return;
      }
      const location = `http://name:word@${request.headers.host}/moved`;
      response.writeHead(302, { location }).end();
    }),
  );
  assert.equal((await get(server)).kind, "downloaded");
  assert.ok(server.requests.every(({ headers }) => headers.authorization === undefined));
});

test("a file of the limit's size is taken, and one byte more is not", async () => {
  const whole = { ...limits, binary: binary.length, signature: signature.length };
  // The size is said before the file, or is not said at all.
  for (const said of [true, false]) {
    await using server = await serve((request, response) => {
      const file = isSignature(request) ? signature : binary;
      if (said) {
        response.setHeader("content-length", file.length);
      } else {
        response.flushHeaders();
      }
      response.end(file);
    });
    assert.equal((await get(server, { limits: whole })).kind, "downloaded");
    failed(
      await get(server, { limits: { ...whole, binary: binary.length - 1 } }),
      /ferr-x86_64-unknown-linux-musl is larger than 15 bytes/,
    );
    failed(
      await get(server, { limits: { ...whole, signature: signature.length - 1 } }),
      /\.sig is larger than/,
    );
  }
});

test("a file with no end is stopped at the limit", async () => {
  let sent = 0;
  await using server = await serve(
    onlyBinary((_, response) => {
      const part = Buffer.alloc(64 * 1024);
      const more = (): void => {
        while (!response.destroyed) {
          sent += part.length;
          if (!response.write(part)) {
            response.once("drain", more);
            return;
          }
        }
      };
      more();
    }),
  );
  const result = await get(server, { limits: { ...limits, binary: 1024 * 1024 } });
  failed(result, /larger than 1048576 bytes/);
  // What the system holds between the two sides comes on top.
  assert.ok(sent < 64 * 1024 * 1024, String(sent));
});

test("a file in very small parts costs no more memory than its size", async () => {
  // Each part of one byte takes six on the wire.
  const parts = Buffer.from("1\r\na\r\n".repeat(16 * 1024));
  await using server = await serve(
    onlyBinary((_, response) => {
      const { socket } = response;
      assert.ok(socket !== null);
      socket.write("HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n");
      const more = (): void => {
        while (!socket.destroyed) {
          if (!socket.write(parts)) {
            socket.once("drain", more);
            return;
          }
        }
      };
      more();
    }),
  );
  const before = process.memoryUsage().heapUsed;
  let most = 0;
  const watch = setInterval(() => {
    most = Math.max(most, process.memoryUsage().heapUsed - before);
  }, 5);
  // It is work for the CPU, and busy runners in CI have taken more than 20 seconds.
  const result = await get(server, {
    limits: { ...limits, binary: 2 * 1024 * 1024, total: 120_000 },
  });
  clearInterval(watch);
  failed(result, /larger than 2097152 bytes/);
  // To keep two million parts would take several times this.
  assert.ok(most < 100 * 1024 * 1024, String(most));
});

test("a file that is cut short is a failure", async () => {
  await using said = await serve(
    onlyBinary((_, response) => {
      response.setHeader("content-length", binary.length);
      response.write(binary.subarray(1), () => response.destroy());
    }),
  );
  failed(await get(said), /cut short|cannot be read/);
  // Without a size, only the missing end of the last part shows it.
  await using unsaid = await serve(
    onlyBinary((_, response) => {
      response.write(binary, () => response.destroy());
    }),
  );
  failed(await get(unsaid), /cut short|cannot be read/);
});

test("a server that never answers, or stops in the middle, is given up", async () => {
  await using silent = await serve(onlyBinary(() => {}));
  failed(await get(silent, { limits: impatient }), /sent nothing for 0.2 seconds/);
  await using stops = await serve(
    onlyBinary((_, response) => void response.write(binary.subarray(0, 4))),
  );
  failed(await get(stops, { limits: impatient }), /sent nothing for 0.2 seconds/);
});

test("a slow file is taken as long as something keeps coming", async () => {
  await using server = await serve(
    onlyBinary((_, response) => {
      let sent = 0;
      const drip = setInterval(() => {
        response.write(binary.subarray(sent, sent + 1));
        sent += 1;
        if (sent === binary.length) {
          clearInterval(drip);
          response.end();
        }
      }, 50);
    }),
  );
  // The whole file takes longer than the limit on silence.
  const started = Date.now();
  const result = await get(server, { limits: { ...limits, idle: 500 } });
  assert.equal(result.kind, "downloaded", JSON.stringify(result));
  assert.ok(Date.now() - started > 600);
});

test("an answer that is not one is a failure at once", { timeout: 5_000 }, async () => {
  await using upgrade = await serve(
    onlyBinary((_, response) => {
      response.socket?.write(
        "HTTP/1.1 101 Switching Protocols\r\nconnection: upgrade\r\nupgrade: a\r\n\r\n",
      );
    }),
  );
  failed(await get(upgrade), /closed the connection without an answer/);
  await using nonsense = await serve(
    onlyBinary((_, response) => void response.socket?.end("not HTTP\r\n\r\n")),
  );
  failed(await get(nonsense), /cannot be read/);
});

test("over HTTPS a file is taken only from a server whose certificate is trusted", async () => {
  const own = certificate();
  await using server = await serve((request, response) => {
    response.end(isSignature(request) ? signature : binary);
  }, own);
  // The rule that ships, with this machine's address in the place of the one that ships.
  const source = { releases: server.source.releases, isAllowed };
  failed(await get(server, { source }), /cannot be read: .*certificate/);
  assert.equal(server.requests.length, 0);

  globalAgent.options.ca = own.cert;
  try {
    assert.deepEqual(await get(server, { source }), { kind: "downloaded", binary, signature });
  } finally {
    delete globalAgent.options.ca;
  }
});

test("no connection is left open", { timeout: 5_000 }, async () => {
  await using server = await serve((request, response) => {
    response.end(isSignature(request) ? signature : binary);
  });
  await get(server);
  for (const { socket } of server.requests) {
    if (!socket.destroyed) {
      await once(socket, "close");
    }
  }
});

test("a server that sends a byte now and then runs out of time", async () => {
  await using server = await serve(
    onlyBinary((_, response) => {
      const drip = setInterval(() => response.write("a"), 20);
      response.on("close", () => clearInterval(drip));
    }),
  );
  const result = await get(server, { limits: { ...limits, idle: 10_000, total: 300 } });
  failed(result, /^it took longer than 0.3 seconds$/);
});

test("when one file fails the other request ends", { timeout: 5_000 }, async () => {
  let closed: Promise<unknown> | undefined;
  await using server = await serve((request, response) => {
    if (isSignature(request)) {
      closed = once(response, "close");
      return;
    }
    // Once the other request is there too.
    const wait = setInterval(() => {
      if (closed !== undefined) {
        clearInterval(wait);
        response.writeHead(404).end();
      }
    }, 5);
  });
  const slow = { ...limits, idle: 60_000, total: 60_000 };
  failed(await get(server, { limits: slow }), /answered with 404/);
  await closed;
});

test("a server that is not there is a failure", async () => {
  const server = await serve(() => {});
  await server[Symbol.asyncDispose]();
  failed(await get(server), /cannot be read: .*ECONNREFUSED/);
});

test("the files are asked for by the names that the release job gives them", () => {
  assert.deepEqual(
    names.files.map(({ target, binary, signature }) => ({ target, binary, signature })),
    TARGETS.map((made) => ({
      target: made,
      binary: binaryName(made),
      signature: signatureName(made),
    })),
  );
});
