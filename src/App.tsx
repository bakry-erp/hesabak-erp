import { useEffect } from "react";
import { isTauri } from "@tauri-apps/api/core";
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

function BrowserRuntimeWarning() {
  return (
    <main dir="rtl" className="flex min-h-screen items-center justify-center bg-background px-5 py-10 text-foreground">
      <section className="w-full max-w-xl rounded-3xl border bg-card p-8 text-center shadow-xl">
        <div className="mx-auto mb-5 flex size-14 items-center justify-center rounded-2xl bg-amber-500/10 text-amber-600">
          <span className="text-2xl">!</span>
        </div>
        <h1 className="text-2xl font-bold">هذه ليست نسخة التشغيل المحلي</h1>
        <p className="mt-3 text-sm leading-7 text-muted-foreground">
          تم فتح حسابك ERP داخل متصفح أو صفحة ويب. هذه البيئة لا تستطيع الوصول إلى قاعدة SQLite الموجودة على جهاز Windows؛ لذلك لن نعرض شاشات فارغة أو نوهمك بأن البيانات حُذفت.
        </p>
        <div className="mt-5 rounded-xl border bg-muted/40 p-4 text-right text-sm leading-7">
          <p className="font-semibold">لتشغيل بياناتك المحلية:</p>
          <p>افتح تطبيق «حسابك ERP» المثبت على جهازك من اختصار سطح المكتب أو قائمة Start.</p>
          <p>داخل التطبيق المحلي تكون قاعدة البيانات في مجلد بيانات حساب Windows، ولا يتطلب فتحها اتصالًا بالإنترنت.</p>
        </div>
        <p className="mt-5 text-xs text-muted-foreground">لن يتم إنشاء قاعدة بيانات فارغة بديلة في المتصفح.</p>
      </section>
    </main>
  );
}

function App() {
  const bootstrap = useAuthStore((state) => state.bootstrap);
  const isAuthenticated = useAuthStore((state) => state.isAuthenticated);

  useEffect(() => {
    if (!isTauri()) return;
    applyUiTheme(readCachedTheme());
    void bootstrap().catch(() => undefined);
  }, [bootstrap]);

  useEffect(() => {
    if (!isTauri() || !isAuthenticated) return;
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

  if (!isTauri()) return <BrowserRuntimeWarning />;
  return <RouterProvider router={router} />;
}

export default App;
