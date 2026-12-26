// What every screen needs: the settings, and a way to get to the other screens.

import { createContext, use } from "react";

import type { Line } from "./chess.ts";
import type { Overview, Settings, Side } from "./types.ts";

export type Place =
  | { name: "today" }
  /** With a line, a new game starts from there. */
  | { name: "play"; from?: { line: Line; side: Side } }
  | { name: "openings"; opening?: number; repeat?: boolean }
  | { name: "tactics"; theme?: string; repeat?: boolean }
  | { name: "checkmates" }
  | { name: "games"; game?: number; mistakes?: boolean }
  | { name: "bot" }
  | { name: "settings" };

export interface AppState {
  overview: Overview;
  settings: Settings;
  /** Saves the settings that are given and keeps the others. */
  update: (change: Partial<Settings>) => void;
  go: (place: Place) => void;
}

export const AppContext = createContext<AppState | null>(null);

export function useApp(): AppState {
  const app = use(AppContext);
  if (!app) throw new Error("useApp works only inside the application.");
  return app;
}
