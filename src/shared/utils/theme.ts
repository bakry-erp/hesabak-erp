export type UITheme = "light" | "dark" | "bluegold";

export function normalizeUiTheme(value: unknown): UITheme {
  return value === "dark" || value === "bluegold" ? value : "light";
}

export function applyUiTheme(value: unknown): void {
  if (typeof document === "undefined") return;

  const theme = normalizeUiTheme(value);
  const isDarkSurface = theme !== "light";

  document.documentElement.dataset.theme = theme;
  document.documentElement.classList.toggle("dark", isDarkSurface);

  if (document.body) {
    document.body.dataset.theme = theme;
    document.body.classList.toggle("dark", isDarkSurface);
  }
}
