import { useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useQueryClient } from "@tanstack/react-query";
import { listen } from "@tauri-apps/api/event";
import { Outlet, useLocation } from "react-router-dom";
import { LoaderCircle } from "lucide-react";
import { toast } from "sonner";

import { ErrorBoundary } from "@/app/ErrorBoundary";
import { Sidebar } from "@/app/sidebar/Sidebar";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { NotificationBell } from "@/modules/notifications/NotificationBell";
import { parseAppError } from "@/modules/items/utils";
import { OpenSessionDialog } from "@/modules/sessions/OpenSessionDialog";
import { type SessionState, useSessionStore } from "@/store/sessionSlice";
import SetupWizard from "@/app/setup/SetupWizard";
import { invoke } from "@/shared/utils/invoke";
import { useAuthStore } from "@/store/authSlice";
import { preloadAppRoutes, preloadAppData } from "@/app/router";

const SIDEBAR_WIDTH = 240;

export function AppLayout() {
  const location = useLocation();
  const queryClient = useQueryClient();
  const canViewFinancials = useAuthStore((state) => state.canAccess("reports"));
  const user = useAuthStore((state) => state.user);
  const [isBackingUp, setIsBackingUp] = useState(false);
  const backupInProgress = useRef(false);
  const activeSession = useSessionStore((state: SessionState) => state.activeSession);
  const fetchActiveSession = useSessionStore((state: SessionState) => state.fetchActiveSession);
  const [isOpenDialogVisible, setIsOpenDialogVisible] = useState(false);
  const [isFirstLaunch, setIsFirstLaunch] = useState<boolean | null>(null);

  useEffect(() => {
    void Promise.allSettled([preloadAppRoutes(), preloadAppData(queryClient, canViewFinancials)]);
  }, [queryClient, canViewFinancials]);

  useEffect(() => {
    const handleKeyDown = async (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
      if (event.key === "F5" && !event.ctrlKey && !event.altKey && !event.metaKey) {
        event.preventDefault();
        event.stopImmediatePropagation();
        if (event.repeat || backupInProgress.current) return;
        if (user?.role !== "admin") {
          toast.error("النسخ الاحتياطي عبر F5 متاح للمدير فقط");
          return;
        }
        backupInProgress.current = true;
        setIsBackingUp(true);
        try {
          const backup = await invoke<{ filename: string }>("trigger_backup", { format: "sqlite" }, { toast: false });
          await queryClient.invalidateQueries({ queryKey: ["backups"] });
          toast.success(`تم إنشاء النسخة الاحتياطية بنجاح: ${backup.filename}`);
        } catch (error) {
          toast.error(parseAppError(error).message_ar);
        } finally {
          backupInProgress.current = false;
          setIsBackingUp(false);
        }
        return;
      }
      if (event.key === "F11") {
        event.preventDefault();
        event.stopImmediatePropagation();
        if (event.repeat) return;
        try {
          const currentWindow = getCurrentWindow();
          await currentWindow.setFullscreen(!(await currentWindow.isFullscreen()));
        } catch (error) {
          console.error("Unable to toggle fullscreen:", error);
          toast.error("تعذر تغيير وضع ملء الشاشة");
        }
        return;
      }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") {
        event.preventDefault();
        event.stopImmediatePropagation();
        if (!event.repeat) window.print();
      }
    };
    window.addEventListener("keydown", handleKeyDown, true);
    return () => window.removeEventListener("keydown", handleKeyDown, true);
  }, [queryClient, user?.role]);



  useEffect(() => {
    void fetchActiveSession().catch((error: unknown) => {
      toast.error(parseAppError(error).message_ar);
    });
  }, [fetchActiveSession]);

  useEffect(() => {
    void invoke<boolean>("is_first_launch")
      .then(setIsFirstLaunch)
      .catch(() => setIsFirstLaunch(false));
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void listen("print_failed", () => {
      toast.error("فشلت الطباعة — تأكد من اتصال الطابعة");
    }).then((unsubscribe) => { unlisten = unsubscribe; });
    return () => { unlisten?.(); };
  }, []);

  const cashierName = activeSession ? `الكاشير ${activeSession.cashier_id}` : null;
  const currentDate = new Intl.DateTimeFormat("ar-EG", {
    weekday: "long",
    year: "numeric",
    month: "long",
    day: "numeric",
  }).format(new Date());

  if (isFirstLaunch === null) {
    return (
      <div className="flex items-center justify-center h-screen">
        <div className="animate-spin rounded-full h-8 w-8 border-b-2 border-primary" />
      </div>
    );
  }
  if (isFirstLaunch === true) return <SetupWizard onComplete={() => setIsFirstLaunch(false)} />;

  return (
    <div className="min-h-screen bg-background text-foreground">
      <Sidebar />
      <main className="min-h-screen" style={{ marginRight: `${SIDEBAR_WIDTH}px` }}>
        <header className="sticky top-0 z-10 border-b border-border bg-background/95 px-6 py-4 backdrop-blur">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <p className="text-lg font-semibold">إدارة الجلسة الحالية</p>
              <p className="text-sm text-muted-foreground">{currentDate}</p>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              {activeSession ? (
                <>
                  <Badge className="bg-emerald-100 text-emerald-800 hover:bg-emerald-100">وردية مفتوحة</Badge>
                  <Badge variant="outline">{cashierName}</Badge>
                </>
              ) : (
                <>
                  <Badge variant="destructive">لا توجد وردية</Badge>
                  <Button onClick={() => setIsOpenDialogVisible(true)}>بدء الوردية</Button>
                </>
              )}
              <NotificationBell />
            </div>
          </div>
        </header>
        <ErrorBoundary key={location.pathname}>
          <Outlet />
        </ErrorBoundary>
      </main>
      <OpenSessionDialog open={isOpenDialogVisible} onOpenChange={setIsOpenDialogVisible} />

      {isBackingUp ? (
        <div className="fixed inset-0 z-[100] flex items-center justify-center bg-background/75 backdrop-blur-sm" role="status" aria-live="polite">
          <div className="flex min-w-64 flex-col items-center gap-4 rounded-3xl border bg-card px-10 py-8 text-center shadow-2xl">
            <div className="relative flex size-16 items-center justify-center rounded-full bg-primary/10 text-primary">
              <LoaderCircle className="size-10 animate-spin" />
              <span className="absolute inset-0 animate-ping rounded-full border border-primary/30" />
            </div>
            <p className="text-base font-semibold">جارٍ إنشاء النسخة الاحتياطية</p>
            <p className="text-sm text-muted-foreground">نحفظ بياناتك بأمان، من فضلك انتظر...</p>
          </div>
        </div>
      ) : null}
    </div>
  );
}
