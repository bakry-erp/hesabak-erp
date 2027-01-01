import { useEffect } from "react";
import { RouterProvider } from "react-router-dom";

import { router } from "@/app/router";
import { useAuthStore } from "@/store/authSlice";
import { invoke } from "@/shared/utils/invoke";
import { applyUiTheme } from "@/shared/utils/theme";

function readCachedTheme(): "light" | "dark" | "bluegold" {
  try {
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
    // Apply the last saved theme before authentication/bootstrap completes.
    // Never force light mode merely because the user is currently logged out.
    applyUiTheme(readCachedTheme());
    void bootstrap().catch(() => {
      // The invoke wrapper already reported the error.
    });
  }, [bootstrap]);

  useEffect(() => {
    if (!isAuthenticated) return;

    let active = true;
    void invoke<Record<string, string>>("get_settings", undefined, { toast: false })
      .then((settings) => {
        if (!active) return;
        const theme = settings.ui_theme === "dark" || settings.ui_theme === "bluegold"
          ? settings.ui_theme
          : "light";
        try {
          localStorage.setItem("hesabak.ui.theme", theme);
        } catch {
          // SQLite remains the source of truth.
        }
        applyUiTheme(theme);
      })
      .catch(() => {
        // Keep the cached theme instead of flashing back to white.
      });

    return () => {
      active = false;
    };
  }, [isAuthenticated]);

  return <RouterProvider router={router} />;
}

export default App;
