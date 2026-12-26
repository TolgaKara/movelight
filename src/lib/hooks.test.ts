import { mockIPC } from "@tauri-apps/api/mocks";
import { renderHook } from "@testing-library/react";
import { expect, it, vi } from "vitest";

import { NEW_LINE } from "./chess.ts";
import { useCoach } from "./hooks.ts";

it("ends the old question before it asks the coach a new one", async () => {
  const received: string[] = [];
  let confirmStop = () => {
    // Nothing to confirm yet.
  };
  mockIPC(
    (command) => {
      received.push(command);
      if (command !== "stop_coach") return null;
      return new Promise<void>((resolve) => {
        confirmStop = resolve;
      });
    },
    { shouldMockEvents: true },
  );
  const { rerender } = renderHook(({ line }) => useCoach(line, 1), {
    initialProps: { line: NEW_LINE },
  });
  rerender({ line: { ...NEW_LINE, moves: ["e2e4"] } });
  await vi.waitFor(() => {
    expect(received).toEqual(["ask_coach", "stop_coach"]);
  });
  confirmStop();
  await vi.waitFor(() => {
    expect(received).toEqual(["ask_coach", "stop_coach", "ask_coach"]);
  });
});
