import "./app.css";

import { useCallback, useEffect, useMemo, useState } from "react";

import { AppContext, type AppState, type Place } from "./lib/app.ts";
import { backend, messageOf } from "./lib/backend.ts";
import { useLoad } from "./lib/hooks.ts";
import { enableSound } from "./lib/sound.ts";
import { useStore } from "./lib/store.ts";
import type { Appearance, Overview, Settings } from "./lib/types.ts";
import { ErrorBoundary } from "./parts/error-boundary.tsx";
import { Sign } from "./parts/sign.tsx";
import { botState, watchBot } from "./screens/bot-state.ts";
import { BotScreen } from "./screens/bot.tsx";
import { Checkmates } from "./screens/checkmates.tsx";
import { Games } from "./screens/games.tsx";
import { Openings } from "./screens/openings.tsx";
import { Play } from "./screens/play.tsx";
import { SettingsScreen } from "./screens/settings.tsx";
import { Tactics } from "./screens/tactics.tsx";
import { Today } from "./screens/today.tsx";
import { Welcome } from "./screens/welcome.tsx";

const NAVIGATION: { name: Place["name"]; label: string }[] = [
  { name: "today", label: "Today" },
  { name: "play", label: "Play" },
  { name: "openings", label: "Openings" },
  { name: "tactics", label: "Tactics" },
  { name: "checkmates", label: "Checkmates" },
  { name: "games", label: "My games" },
  { name: "bot", label: "Lichess bot" },
  { name: "settings", label: "Settings" },
];

export function App() {
  const { data: overview, error } = useLoad(backend.overview);
  if (error) {
    return (
      <main className="alone">
        <Sign tone="stop" title="Movelight cannot start" text={error} />
      </main>
    );
  }
  return overview && <Shell overview={overview} />;
}

function Shell({ overview }: { overview: Overview }) {
  const [settings, setSettings] = useState(overview.settings);
  const [visit, setVisit] = useState<{ place: Place; count: number }>({
    place: { name: "today" },
    count: 0,
  });
  const [problem, setProblem] = useState<string | null>(null);
  // Hardly anybody has a bot. Without one, the way there leads through the settings.
  const hasBot = useStore(botState).name !== null;
  const sections = NAVIGATION.filter(({ name }) => name !== "bot" || hasBot);
  useTheme(settings.appearance);
  useEffect(() => {
    enableSound(settings.sound);
  }, [settings.sound]);

  useEffect(watchBot, []);

  const update = useCallback(
    (change: Partial<Settings>) => {
      const next = { ...settings, ...change };
      setSettings(next);
      backend.saveSettings(next).catch((reason: unknown) => {
        setProblem(messageOf(reason));
      });
    },
    [settings],
  );
  const go = useCallback((place: Place) => {
    setVisit(({ count }) => ({ place, count: count + 1 }));
  }, []);
  const app = useMemo<AppState>(
    () => ({ overview, settings, update, go }),
    [overview, settings, update, go],
  );

  if (settings.startRating === null) {
    return (
      <AppContext value={app}>
        <Welcome />
      </AppContext>
    );
  }
  return (
    <AppContext value={app}>
      <div className="shell">
        <nav className="navigation" aria-label="Sections">
          <ul>
            {sections.map(({ name, label }) => (
              <li key={name}>
                <button
                  type="button"
                  aria-current={name === visit.place.name ? "page" : undefined}
                  onClick={() => {
                    go({ name });
                  }}
                >
                  {label}
                </button>
              </li>
            ))}
          </ul>
        </nav>
        <main key={visit.count}>
          {problem && <p role="alert">{problem}</p>}
          <ErrorBoundary>
            <Screen place={visit.place} />
          </ErrorBoundary>
        </main>
      </div>
    </AppContext>
  );
}

function Screen({ place }: { place: Place }) {
  switch (place.name) {
    case "today":
      return <Today />;
    case "play":
      return <Play {...(place.from && { from: place.from })} />;
    case "openings":
      return <Openings opening={place.opening} repeat={place.repeat} />;
    case "tactics":
      return <Tactics theme={place.theme} repeat={place.repeat} />;
    case "checkmates":
      return <Checkmates />;
    case "games":
      return <Games game={place.game} mistakes={place.mistakes} />;
    case "bot":
      return <BotScreen />;
    case "settings":
      return <SettingsScreen />;
  }
}

function useTheme(appearance: Appearance) {
  useEffect(() => {
    const night = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const system = night.matches ? "dark" : "light";
      document.documentElement.dataset.theme =
        appearance === "system" ? system : appearance;
    };
    apply();
    night.addEventListener("change", apply);
    return () => {
      night.removeEventListener("change", apply);
    };
  }, [appearance]);
}
