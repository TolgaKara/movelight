import { Component, type ReactNode } from "react";

import { messageOf } from "../lib/backend.ts";
import { Sign } from "./sign.tsx";

interface State {
  message: string | null;
}

/** Shows a way out if a screen fails. Without it, the window would stay empty. */
export class ErrorBoundary extends Component<{ children: ReactNode }, State> {
  override state: State = { message: null };

  static getDerivedStateFromError(error: unknown) {
    return { message: messageOf(error) };
  }

  override render() {
    const { message } = this.state;
    if (message === null) return this.props.children;
    return (
      <div className="alone">
        <Sign tone="stop" title="This screen failed" text={message}>
          <button
            type="button"
            className="button"
            data-kind="main"
            onClick={() => {
              window.location.reload();
            }}
          >
            Start again
          </button>
        </Sign>
      </div>
    );
  }
}
