import { isSliderKey } from "../lib/controls";

interface SliderProps {
  label: string;
  value: number;
  min?: number;
  max?: number;
  step?: number;
  disabled?: boolean;
  display?: string;
  onChange: (value: number) => void;
  onCommit?: (value: number) => void;
}

export function Slider({
  label,
  value,
  min = 0,
  max = 100,
  step = 1,
  disabled = false,
  display,
  onChange,
  onCommit,
}: SliderProps) {
  const shown = Number.isFinite(value) ? value : min;
  return (
    <label className={`slider${disabled ? " is-disabled" : ""}`}>
      <span className="slider-label">{label}</span>
      <span className="slider-value">{display ?? Math.round(shown)}</span>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={shown}
        disabled={disabled}
        aria-label={label}
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuenow={shown}
        aria-valuetext={display}
        onChange={(event) => onChange(Number(event.target.value))}
        onPointerUp={(event) => onCommit?.(Number((event.target as HTMLInputElement).value))}
        onKeyUp={(event) => {
          if (isSliderKey(event.key)) onCommit?.(Number(event.currentTarget.value));
        }}
      />
    </label>
  );
}
