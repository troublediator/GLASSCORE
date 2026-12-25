import type { Settings } from "./types";

export interface ParsedShortcut {
  canonical: string;
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  superKey: boolean;
  key: string;
}

export function parseShortcut(input: string): ParsedShortcut | string {
  const trimmed = input.trim();
  if (!trimmed) return "A shortcut is required.";
  if (trimmed.length > 48) return "That shortcut is too long.";
  const parts = trimmed
    .split("+")
    .map((part) => part.trim())
    .filter(Boolean);
  if (parts.length < 2) return "Use at least one modifier and a key, such as Ctrl+Alt+G.";

  let ctrl = false;
  let alt = false;
  let shift = false;
  let superKey = false;
  let key = "";

  for (let index = 0; index < parts.length; index += 1) {
    const part = parts[index];
    const isLast = index === parts.length - 1;
    const lower = part.toLowerCase();
    const modifier =
      lower === "ctrl" || lower === "control"
        ? "ctrl"
        : lower === "alt" || lower === "opt" || lower === "option"
          ? "alt"
          : lower === "shift"
            ? "shift"
            : lower === "super" || lower === "win" || lower === "meta" || lower === "windows"
              ? "super"
              : null;
    if (modifier) {
      if (isLast) return "The shortcut must end with a letter, number, or function key.";
      if (modifier === "ctrl") {
        if (ctrl) return "Ctrl is repeated.";
        ctrl = true;
      } else if (modifier === "alt") {
        if (alt) return "Alt is repeated.";
        alt = true;
      } else if (modifier === "shift") {
        if (shift) return "Shift is repeated.";
        shift = true;
      } else {
        if (superKey) return "Super is repeated.";
        superKey = true;
      }
      continue;
    }
    if (!isLast) return `"${part}" is not a modifier. Put modifiers before the key.`;
    const canonical = canonicalKey(part);
    if (!canonical) return `"${part}" is not a supported key. Use A–Z, 0–9, or F1–F12.`;
    key = canonical;
  }

  if (!key) return "The shortcut must end with a letter, number, or function key.";
  if (!(ctrl || alt || shift || superKey)) {
    return "Add a modifier so the shortcut does not swallow a normal key.";
  }
  const bits: string[] = [];
  if (ctrl) bits.push("Ctrl");
  if (alt) bits.push("Alt");
  if (shift) bits.push("Shift");
  if (superKey) bits.push("Super");
  bits.push(key);
  return { canonical: bits.join("+"), ctrl, alt, shift, superKey, key };
}

function canonicalKey(part: string): string | null {
  const lower = part.toLowerCase();
  if (lower.length === 1) {
    const ch = lower[0];
    if (ch >= "a" && ch <= "z") return ch.toUpperCase();
    if (ch >= "0" && ch <= "9") return ch;
  }
  const match = /^f(\d{1,2})$/.exec(lower);
  if (match) {
    const number = Number(match[1]);
    if (number >= 1 && number <= 12) return `F${number}`;
  }
  return null;
}

export function validateSettings(settings: Settings): string | null {
  const opacity = settings.appearance.opacity;
  if (!Number.isFinite(opacity) || opacity < 0.45 || opacity > 0.92) {
    return "Glass opacity must stay between 45% and 92%.";
  }
  const active = settings.performance.activeMs;
  const compact = settings.performance.compactMs;
  if (!Number.isInteger(active) || active < 500 || active > 5000) {
    return "The active sample interval must be a whole number from 500 to 5000 ms.";
  }
  if (!Number.isInteger(compact) || compact < 1000 || compact > 30000) {
    return "The quiet sample interval must be a whole number from 1000 to 30000 ms.";
  }
  if (compact < active) {
    return "The quiet interval cannot be shorter than the active interval.";
  }
  const desktopFlags = [
    settings.desktop.enabled,
    settings.desktop.topbar,
    settings.desktop.dock,
    settings.desktop.widgets,
  ];
  if (desktopFlags.some((value) => typeof value !== "boolean")) {
    return "Desktop overlay settings must be enabled or disabled.";
  }
  const themes = ["dark", "light", "pure", "midnight", "system"];
  if (!themes.includes(settings.theme)) return "Choose one of the GLASSCORE themes.";
  const toggle = parseShortcut(settings.shortcuts.toggleIsland);
  if (typeof toggle === "string") return toggle;
  const open = parseShortcut(settings.shortcuts.openCenter);
  if (typeof open === "string") return open;
  if (toggle.canonical === open.canonical) return "The two shortcuts must be different.";
  const position = [settings.island.x, settings.island.y];
  if (position.some((value) => value !== null && !Number.isInteger(value))) {
    return "The island position is not a whole pixel value.";
  }
  return null;
}
