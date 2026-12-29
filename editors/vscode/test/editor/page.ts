// Reads what the window of VS Code shows, through the debugging port that the run opens on this machine.

import { readFileSync } from "node:fs";
import * as path from "node:path";

/** Runs an expression in the window, and gives its value. */
export async function evaluate<T>(user: string, expression: string): Promise<T> {
  const port = readFileSync(path.join(user, "DevToolsActivePort"), "utf8").split("\n")[0];
  const answer = await fetch(`http://127.0.0.1:${port}/json/list`);
  const pages = (await answer.json()) as {
    type: string;
    url: string;
    webSocketDebuggerUrl: string;
  }[];
  const page = pages.find(({ type, url }) => type === "page" && url.includes("workbench"));
  if (page === undefined) {
    throw new Error("VS Code has no window");
  }
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  try {
    return await new Promise<T>((resolve, reject) => {
      socket.addEventListener("error", () => reject(new Error("the window can't be read")));
      socket.addEventListener("open", () =>
        socket.send(
          JSON.stringify({
            id: 1,
            method: "Runtime.evaluate",
            params: { expression, returnByValue: true, awaitPromise: true },
          }),
        ),
      );
      socket.addEventListener("message", ({ data }) => {
        const { id, result } = JSON.parse(String(data));
        if (id === 1) {
          resolve(result.result.value as T);
        }
      });
    });
  } finally {
    socket.close();
  }
}

/** Where VS Code shows notifications: by themselves, or in their list while it is open. */
const PLACES = ":is(.notifications-toasts, .notifications-center.visible)";

/** The text of each notification that is shown. */
export function notifications(user: string): Promise<string[]> {
  return evaluate(
    user,
    `[...document.querySelectorAll('${PLACES} .notification-list-item-message')].map((e) => e.textContent)`,
  );
}

/** Presses a button of a notification. */
export function press(user: string, button: string): Promise<boolean> {
  return evaluate(
    user,
    `(() => {
      const all = [...document.querySelectorAll('${PLACES} .monaco-button')];
      const button = all.find((e) => e.textContent === ${JSON.stringify(button)});
      button?.click();
      return button !== undefined;
    })()`,
  );
}
