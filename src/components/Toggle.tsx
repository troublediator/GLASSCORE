interface ToggleProps {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  description?: string;
}

export function Toggle({ label, checked, onChange, description }: ToggleProps) {
  return (
    <div className="set-row">
      <div>
        <div className="set-label">{label}</div>
        {description ? <p className="note">{description}</p> : null}
      </div>
      <button
        type="button"
        className={checked ? "switch on" : "switch"}
        role="switch"
        aria-checked={checked}
        aria-label={label}
        onClick={() => onChange(!checked)}
      >
        <span />
      </button>
    </div>
  );
}
