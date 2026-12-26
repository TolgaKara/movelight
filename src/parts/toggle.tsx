import "./toggle.css";

import type { ReactNode } from "react";

export function Toggle({
  label,
  note,
  checked,
  disabled = false,
  onChange,
}: {
  label: string;
  note?: ReactNode;
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <label className="toggle">
      <input
        type="checkbox"
        role="switch"
        checked={checked}
        disabled={disabled}
        onChange={(event) => {
          onChange(event.target.checked);
        }}
      />
      <span>
        <strong>{label}</strong>
        {note && <span className="soft">{note}</span>}
      </span>
    </label>
  );
}
