import type { ThemeName } from "./types";

export type ResolvedTheme = "dark" | "light" | "pure" | "midnight";

export function resolveTheme(theme: ThemeName, prefersDark: boolean): ResolvedTheme {
  if (theme === "system") return prefersDark ? "dark" : "light";
  return theme;
}

export function applyAppearance(theme: ThemeName, reducedMotion: boolean, opacity: number): void {
  const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const prefersReduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  document.documentElement.dataset.theme = resolveTheme(theme, prefersDark);
  document.documentElement.classList.toggle("reduce-motion", reducedMotion || prefersReduced);
  document.documentElement.style.setProperty("--glass-alpha", opacity.toFixed(3));
}
