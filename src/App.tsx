import { useEffect } from "react";
import { RouterProvider } from "react-router-dom";

import { router } from "@/app/router";
import { useAuthStore } from "@/store/authSlice";
import { invoke } from "@/shared/utils/invoke";
import { applyUiTheme } from "@/shared/utils/theme";

function App() {
  const bootstrap = useAuthStore((state) => state.bootstrap);
  const isAuthenticated = useAuthStore((state) => state.isAuthenticated);
  const mustChangePassword = useAuthStore((state) => state.user?.must_change_password === 1);

  useEffect(() => {
    void bootstrap().catch(() => {
      // The invoke wrapper already reported the error.
    });
  }, [bootstrap]);

  useEffect(() => {
    if (!isAuthenticated || mustChangePassword) {
      applyUiTheme("light");
      return;
    }

    let active = true;
    void invoke<Record<string, string>>("get_settings", undefined, { toast: false })
      .then((settings) => {
        if (active) {
          const theme = settings.ui_theme === "dark" || settings.ui_theme === "bluegold"
            ? settings.ui_theme
            : "light";
          applyUiTheme(theme);
        }
      })
      .catch(() => {
        if (active) applyUiTheme("light");
      });

    return () => {
      active = false;
    };
  }, [isAuthenticated, mustChangePassword]);

  return <RouterProvider router={router} />;
}

export default App;
