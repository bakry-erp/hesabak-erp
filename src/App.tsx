import { useEffect } from "react";
import { RouterProvider } from "react-router-dom";

import { router } from "@/app/router";
import { useAuthStore } from "@/store/authSlice";
import { invoke } from "@/shared/utils/invoke";
import { applyUiTheme } from "@/shared/utils/theme";

function readCachedTheme(): "light" | "dark" | "bluegold" {
  try {
    const cachedSettings = localStorage.getItem("hesabak.settings.cache.v1");
    if (cachedSettings) {
      const parsed = JSON.parse(cachedSettings) as Record<string, unknown>;
      if (parsed.ui_theme === "dark" || parsed.ui_theme === "bluegold" || parsed.ui_theme === "light") {
        return parsed.ui_theme;
      }
    }
    const theme = localStorage.getItem("hesabak.ui.theme");
    return theme === "dark" || theme === "bluegold" ? theme : "light";
  } catch {
    return "light";
  }
}

function App() {
  const bootstrap = useAuthStore((state) => state.bootstrap);
  const isAuthenticated = useAuthStore((state) => state.isAuthenticated);

  useEffect(() => {
    applyUiTheme(readCachedTheme());
    void bootstrap().catch(() => undefined);
  }, [bootstrap]);

  useEffect(() => {
    if (!isAuthenticated) return;
    let active = true;
    void invoke<Record<string, string>>("get_settings", undefined, { toast: false })
      .then((settings) => {
        if (!active || !settings.ui_theme) return;
        const theme = settings.ui_theme === "dark" || settings.ui_theme === "bluegold"
          ? settings.ui_theme
          : settings.ui_theme === "light" ? "light" : null;
        if (!theme) return;
        try {
          localStorage.setItem("hesabak.ui.theme", theme);
          const cached = localStorage.getItem("hesabak.settings.cache.v1");
          const parsed = cached ? JSON.parse(cached) as Record<string, string> : {};
          localStorage.setItem("hesabak.settings.cache.v1", JSON.stringify({ ...parsed, ...settings }));
        } catch {
          // SQLite remains the source of truth.
        }
        applyUiTheme(theme);
      })
      .catch(() => undefined);
    return () => { active = false; };
  }, [isAuthenticated]);

  return <RouterProvider router={router} />;
}

export default App;
