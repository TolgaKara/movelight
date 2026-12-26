import { useCallback, useEffect, useEffectEvent, useState } from "react";

import { backend, listen, messageOf } from "./backend.ts";
import type { Line } from "./chess.ts";
import type { Advice, Score } from "./types.ts";

export interface Loaded<Data> {
  /** What arrived last. It stays until something newer arrives. */
  data: Data | null;
  error: string | null;
  loading: boolean;
  /** Grows with everything that arrives. */
  version: number;
  reload: () => void;
}

/** Loads something now and whenever `load` changes, so `load` has to be stable. */
export function useLoad<Data>(load: () => Promise<Data>): Loaded<Data> {
  const [request, setRequest] = useState(0);
  const [result, setResult] = useState<{
    of: unknown;
    data: Data | null;
    error: string | null;
    version: number;
  }>({ of: null, data: null, error: null, version: 0 });
  useEffect(() => {
    let wanted = true;
    const accept = (data: Data | null, error: string | null) => {
      if (!wanted) return;
      setResult((last) => ({ of: load, data, error, version: last.version + 1 }));
    };
    load().then(
      (data) => {
        accept(data, null);
      },
      (error: unknown) => {
        accept(null, messageOf(error));
      },
    );
    return () => {
      wanted = false;
    };
  }, [load, request]);
  const reload = useCallback(() => {
    setRequest((current) => current + 1);
  }, []);
  return {
    data: result.data,
    error: result.error,
    loading: result.of !== load,
    version: result.version,
    reload,
  };
}

let lastQuestion = 0;
let lastMessage: Promise<unknown> = Promise.resolve();

/** Messages can overtake each other, and a late "stop" would silence the coach. */
function tellCoach(send: () => Promise<unknown>): void {
  lastMessage = lastMessage.then(send, send);
}

export interface Coaching {
  /** Missing until the engine has something useful to say about this position. */
  advice: Advice | null;
  /** The last known score, possibly still that of the position before. */
  score: Score | null;
  error: string | null;
}

/** Below this depth the engine changes its mind too often to be worth showing. */
const USEFUL_DEPTH = 10;

/** Lets the engine think about a position for as long as it is on the screen. */
export function useCoach(line: Line | null, choices: number): Coaching {
  const [state, setState] = useState<Coaching & { line: Line | null }>({
    line: null,
    advice: null,
    score: null,
    error: null,
  });
  useEffect(() => {
    if (!line) return;
    lastQuestion += 1;
    const id = lastQuestion;
    const stopListening = listen("advice", (event) => {
      if (event.id !== id) return;
      if (event.type === "failed") {
        setState((old) => ({ ...old, line, advice: null, error: event.message }));
        return;
      }
      const best = event.choices[0];
      if (!best || (event.depth < USEFUL_DEPTH && !event.finished)) return;
      setState({ line, advice: event, score: best.score, error: null });
    });
    const question = { id, startFen: line.start, moves: [...line.moves], choices };
    tellCoach(() => backend.askCoach(question));
    return () => {
      stopListening();
      tellCoach(backend.stopCoach);
    };
  }, [line, choices]);
  const current = line !== null && state.line === line;
  return {
    advice: current ? state.advice : null,
    score: state.score,
    error: current ? state.error : null,
  };
}

/** Calls the handler for keys that are not meant for a text field. */
export function useKeys(handler: (key: string) => void): void {
  const handle = useEffectEvent(handler);
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const busy =
        event.target instanceof HTMLElement &&
        event.target.closest("input, select, textarea, dialog") !== null;
      if (!busy && !event.metaKey && !event.ctrlKey && !event.altKey) handle(event.key);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
    };
  }, []);
}
