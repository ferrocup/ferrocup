// A server on this machine's own loopback address, in the place of the one that holds releases.

import { type IncomingMessage, type RequestListener, createServer } from "node:http";
import { createServer as createSecureServer } from "node:https";
import type { AddressInfo } from "node:net";

import type { Source } from "../src/download.ts";

export interface TestServer extends AsyncDisposable {
  readonly origin: string;
  /** Takes files from this server alone. */
  readonly source: Source;
  /** What was asked for, in order. */
  readonly requests: IncomingMessage[];
}

/** Starts a server that is gone at the end of the scope. With a certificate, it speaks HTTPS. */
export async function serve(
  answer: RequestListener,
  certificate?: { readonly cert: string; readonly key: string },
): Promise<TestServer> {
  const requests: IncomingMessage[] = [];
  const listener: RequestListener = (request, response) => {
    requests.push(request);
    answer(request, response);
  };
  const server =
    certificate === undefined
      ? createServer(listener)
      : createSecureServer({ ...certificate }, listener);
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const scheme = certificate === undefined ? "http" : "https";
  const origin = `${scheme}://127.0.0.1:${(server.address() as AddressInfo).port}`;
  return {
    origin,
    source: {
      releases: `${origin}/releases`,
      isAllowed: (address) => address.origin === origin,
    },
    requests,
    async [Symbol.asyncDispose]() {
      server.closeAllConnections();
      await new Promise((resolve) => server.close(resolve));
    },
  };
}
