import "./base.css";

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./app.tsx";
import { ErrorBoundary } from "./parts/error-boundary.tsx";

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no root element.");
createRoot(root).render(
  <StrictMode>
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
  </StrictMode>,
);
