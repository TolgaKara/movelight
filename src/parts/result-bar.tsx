import "./result-bar.css";

export interface Part {
  name: string;
  count: number;
  /** Decides on the colour. */
  kind: "white" | "draw" | "black" | "win" | "loss";
}

/** How games ended, as one thin bar. */
export function ResultBar({ parts }: { parts: readonly Part[] }) {
  const text = describeParts(parts);
  return (
    <span className="result-bar" role="img" aria-label={text} title={text}>
      {parts
        .filter(({ count }) => count > 0)
        .map(({ name, count, kind }) => (
          <span key={name} data-kind={kind} style={{ flexGrow: count }} />
        ))}
    </span>
  );
}

export function describeParts(parts: readonly Part[]): string {
  const total = parts.reduce((sum, { count }) => sum + count, 0) || 1;
  return parts
    .map(({ name, count }) => `${name} ${Math.round((count / total) * 100)} %`)
    .join(", ");
}

export function ResultLegend({ parts }: { parts: readonly Omit<Part, "count">[] }) {
  return (
    <ul className="result-legend">
      {parts.map(({ name, kind }) => (
        <li key={name}>
          <span data-kind={kind} />
          {name}
        </li>
      ))}
    </ul>
  );
}
