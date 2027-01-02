import { useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useQueryClient } from "@tanstack/react-query";
import { listen } from "@tauri-apps/api/event";
import { Outlet, useLocation } from "react-router-dom";
import { LoaderCircle, Power, X } from "lucide-react";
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
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { preloadAppRoutes } from "@/app/router";

const SIDEBAR_WIDTH = 240;

export function AppLayout() {
  const location = useLocation();
  const queryClient = useQueryClient();
  const user = useAuthStore((state) => state.user);
  const [closeAppOpen, setCloseAppOpen] = useState(false);
  const [isBackingUp, setIsBackingUp] = useState(false);
  const backupInProgress = useRef(false);
  const activeSession = useSessionStore((state: SessionState) => state.activeSession);
  const fetchActiveSession = useSessionStore((state: SessionState) => state.fetchActiveSession);
  const [isOpenDialogVisible, setIsOpenDialogVisible] = useState(false);
  const [isFirstLaunch, setIsFirstLaunch] = useState<boolean | null>(null);

  useEffect(() => {
    void preloadAppRoutes();
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void getCurrentWindow().onCloseRequested((event) => {
      event.preventDefault();
      setCloseAppOpen(true);
    }).then((dispose) => { unlisten = dispose; });
    return () => { unlisten?.(); };
  }, []);

  useEffect(() => {
    const handleKeyDown = async (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.repeat) return;
      if (event.key === "F5" && !event.ctrlKey && !event.altKey && !event.metaKey) {
        event.preventDefault();
        if (user?.role !== "admin") {
          toast.error("النسخ الاحتياطي عبر F5 متاح للمدير فقط");
          return;
        }
        if (backupInProgress.current) return;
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
        try {
          const window = getCurrentWindow();
          await window.setFullscreen(!(await window.isFullscreen()));
        } catch (error) {
          console.error("Unable to toggle fullscreen:", error);
          toast.error("تعذر تغيير وضع ملء الشاشة");
        }
        return;
      }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "p") {
        event.preventDefault();
        window.print();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [queryClient, user?.role]);

  const confirmCloseApp = async () => {
    setCloseAppOpen(false);
    await getCurrentWindow().destroy();
  };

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
      <Dialog open={closeAppOpen} onOpenChange={setCloseAppOpen}>
        <DialogContent dir="rtl" className="max-w-md">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2"><Power className="size-5 text-destructive" /> تأكيد إغلاق حسابك ERP</DialogTitle>
            <DialogDescription>هل تريد إغلاق البرنامج الآن؟ تأكد من حفظ أي بيانات أدخلتها قبل الخروج.</DialogDescription>
          </DialogHeader>
          <DialogFooter className="flex-row-reverse gap-2">
            <Button variant="destructive" onClick={() => void confirmCloseApp()}>نعم، إغلاق البرنامج</Button>
            <Button variant="outline" onClick={() => setCloseAppOpen(false)}><X className="size-4" /> إلغاء</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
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
