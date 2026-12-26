// Replaces Tauri when the interface runs in an ordinary browser, which only the tests in
// `e2e` do. The other end is src-tauri/examples/browser_bridge.rs.

import type { Transport } from "./backend.ts";

type Handler = (payload: unknown) => void;

const handlers = new Map<string, Set<Handler>>();
let connected: Promise<void> | undefined;

function connect(): Promise<void> {
  connected ??= new Promise((resolve) => {
    const source = new EventSource("/events");
    source.addEventListener("ready", () => {
      resolve();
    });
    source.onmessage = (message: MessageEvent<string>) => {
      const { event, payload } = JSON.parse(message.data) as {
        event: string;
        payload: unknown;
      };
      handlers.get(event)?.forEach((handler) => {
        handler(payload);
      });
    };
  });
  return connected;
}

export const bridge: Transport = {
  call: async (command, input) => {
    await connect();
    const response = await fetch(`/invoke/${command}`, {
      method: "POST",
      body: JSON.stringify(input),
    });
    const answer: unknown = await response.json();

    if (!response.ok) throw answer;
    return answer;
  },
  listen: (name, handler) => {
    const group = handlers.get(name) ?? new Set();
    handlers.set(name, group.add(handler));
    return () => {
      group.delete(handler);
    };
  },
  open: (url) => {
    document.body.dataset.opened = url;
    return Promise.resolve();
  },
};
