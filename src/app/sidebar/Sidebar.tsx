import { useState } from "react";
import packageInfo from "../../../package.json";
import type { LucideIcon } from "lucide-react";
import {
  BarChart3, Building, BookOpen, GitBranch, Landmark, UsersRound, Banknote,
  ReceiptText, ShieldCheck, Bell, LayoutDashboard, Package, Receipt, Settings,
  ShoppingCart, Truck, Users, Wallet, Warehouse, LogOut, UserRound, DoorClosed,
} from "lucide-react";
import { NavLink } from "react-router-dom";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { cn } from "@/lib/utils";
import { useAuthStore } from "@/store/authSlice";
import { defaultSettings, useSettings } from "@/modules/settings/useSettings";
import { CloseSessionDialog } from "@/modules/sessions/CloseSessionDialog";
import { type SessionState, useSessionStore } from "@/store/sessionSlice";
import { BusinessIcon } from "@/shared/components/BusinessIcon";

type NavItem = {
  to: string;
  label: string;
  icon: LucideIcon;
  primary?: boolean;
  end?: boolean;
  feature?: string;
};

const navItems: NavItem[] = [
  { to: "/", label: "لوحة التحكم", icon: LayoutDashboard, end: true },
  { to: "/pos", label: "نقطة البيع", icon: ShoppingCart, primary: true, feature: "pos" },
  { to: "/items", label: "الأصناف", icon: Package, feature: "items" },
  { to: "/sales", label: "المبيعات", icon: Receipt },
  { to: "/purchases", label: "المشتريات", icon: Truck, feature: "purchases" },
  { to: "/customers", label: "العملاء", icon: Users },
  { to: "/suppliers", label: "الموردين", icon: Building },
  { to: "/finance", label: "المالية", icon: Wallet, feature: "finance" },
  { to: "/reports", label: "التقارير", icon: BarChart3, feature: "reports" },
  { to: "/settings", label: "الإعدادات", icon: Settings, feature: "settings" },
  { to: "/accounting", label: "المحاسبة العامة", icon: BookOpen, feature: "accounting" },
  { to: "/branches", label: "الفروع", icon: GitBranch, feature: "branches" },
  { to: "/assets", label: "الأصول الثابتة", icon: Landmark, feature: "assets" },
  { to: "/hr", label: "الموارد البشرية", icon: UsersRound, feature: "hr" },
  { to: "/payroll", label: "الرواتب", icon: Banknote, feature: "payroll" },
  { to: "/tax", label: "الضرائب", icon: ReceiptText, feature: "tax" },
  { to: "/audit", label: "سجل المراجعة", icon: ShieldCheck, feature: "audit" },
  { to: "/notifications", label: "التنبيهات", icon: Bell, feature: "notifications" },
  { to: "/warehouses", label: "المخازن والتحويلات", icon: Warehouse, feature: "warehouses" },
];

export function Sidebar() {
  const { settings } = useSettings();
  const canAccess = useAuthStore((state) => state.canAccess);
  const user = useAuthStore((state) => state.user);
  const logout = useAuthStore((state) => state.logout);
  const activeSession = useSessionStore((state: SessionState) => state.activeSession);
  const [logoutDialogOpen, setLogoutDialogOpen] = useState(false);
  const [closeSessionOpen, setCloseSessionOpen] = useState(false);

  const visibleNavItems = navItems.filter(({ feature }) => !feature || canAccess(feature));
  const roleLabel = user?.role === "admin" ? "مدير" : user?.role === "cashier" ? "كاشير" : "محاسب";
  const roleCode = user?.role === "admin" ? "ADMIN" : user?.role === "cashier" ? "CASHIER" : "ACCOUNTANT";

  const confirmLogout = () => {
    logout();
    setLogoutDialogOpen(false);
  };

  return (
    <>
      <aside className="fixed inset-y-0 right-0 z-20 flex w-[240px] flex-col border-l border-sidebar-border bg-sidebar text-sidebar-foreground">
        <div className="border-b border-sidebar-border px-6 py-6">
          <div className="flex items-center gap-3">
            <span className="flex h-10 w-10 items-center justify-center rounded-xl bg-sidebar-primary/10 text-sidebar-primary">
              <BusinessIcon name={settings.shopIconName} className="h-6 w-6" />
            </span>
            <h1 className="min-w-0 text-xl font-semibold tracking-tight">{settings.shopName && settings.shopName !== defaultSettings.shopName ? settings.shopName : "حسابك ERP"}</h1>
          </div>
          {user ? <p className="mt-2 text-xs text-sidebar-foreground/70">{user.name} · {roleLabel}</p> : null}
        </div>

        <nav className="flex-1 space-y-2 overflow-y-auto px-4 py-6">
          {visibleNavItems.map(({ to, label, icon: Icon, primary, end }) => (
            <NavLink
              key={to}
              to={to}
              end={end}
              className={({ isActive }) => cn(
                "relative flex items-center justify-between rounded-xl border px-4 py-3 text-sm font-medium transition-colors",
                primary ? "border-transparent text-sidebar-primary hover:bg-sidebar-primary/8" : "border-transparent text-sidebar-foreground/80 hover:bg-sidebar-accent hover:text-sidebar-accent-foreground",
                isActive && "border-sidebar-border bg-sidebar-accent font-semibold text-sidebar-accent-foreground shadow-sm before:absolute before:inset-y-2 before:right-0 before:w-1 before:rounded-full before:bg-sidebar-primary",
              )}
            >
              <span>{label}</span>
              <Icon className="h-4 w-4 shrink-0" />
            </NavLink>
          ))}
        </nav>

        <div className="border-t border-sidebar-border px-4 py-4">
          <button
            type="button"
            className="flex w-full items-center justify-between rounded-xl border border-sidebar-border bg-sidebar-accent/60 px-3 py-3 text-right transition-colors hover:bg-sidebar-accent"
            onClick={() => setLogoutDialogOpen(true)}
          >
            <span className="flex min-w-0 items-center gap-2">
              <UserRound className="size-5 shrink-0 text-sidebar-primary" />
              <span className="min-w-0">
                <span className="block truncate text-sm font-semibold">{user?.name ?? "مستخدم النظام"}</span>
                <span className="mt-0.5 block text-xs text-muted-foreground">{roleLabel} · {roleCode}</span>
              </span>
            </span>
            <LogOut className="size-4 shrink-0 text-sidebar-primary" />
          </button>

          {activeSession ? (
            <Button className="mt-2 w-full justify-center" variant="outline" onClick={() => setCloseSessionOpen(true)}>
              <DoorClosed className="size-4" />
              إغلاق الوردية
            </Button>
          ) : (
            <p className="mt-2 rounded-lg bg-muted/30 px-3 py-2 text-center text-xs text-muted-foreground">لا توجد وردية مفتوحة</p>
          )}

          <div className="mt-4 border-t border-sidebar-border/70 pt-3 text-center">
            <p className="text-[11px] text-muted-foreground">تطوير</p>
            <p className="text-xs font-semibold">Hossam Hamaki</p>
            <p dir="ltr" className="mt-1 text-xs text-muted-foreground">01105353506</p>
            <details className="mt-2 text-right">
              <summary className="cursor-pointer list-none text-center text-xs text-sidebar-primary hover:underline">الإصدار {packageInfo.version} · تفاصيل التحديث</summary>
              <div className="mt-2 rounded-lg bg-sidebar-accent/70 p-2 text-[11px] leading-5 text-sidebar-foreground/80">
                <p className="font-semibold">آخر تحديث على فرع التطوير</p>
                <p>تثبيت جلسات الدخول محليًا وربطها بقاعدة SQLite.</p>
                <p>تشغيل مركز الإشعارات المحلي مع إعدادات الصوت والأنواع.</p>
              </div>
            </details>
          </div>
        </div>
      </aside>

      <Dialog open={logoutDialogOpen} onOpenChange={setLogoutDialogOpen}>
        <DialogContent dir="rtl">
          <DialogHeader>
            <DialogTitle>تأكيد تسجيل الخروج</DialogTitle>
            <DialogDescription>هل تريد تسجيل الخروج من حساب {user?.name ?? "المستخدم الحالي"}؟</DialogDescription>
          </DialogHeader>
          <DialogFooter className="flex-row-reverse gap-2">
            <Button variant="destructive" onClick={confirmLogout}>نعم، تسجيل الخروج</Button>
            <Button variant="outline" onClick={() => setLogoutDialogOpen(false)}>إلغاء</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <CloseSessionDialog
        open={closeSessionOpen}
        onOpenChange={setCloseSessionOpen}
        session={activeSession}
      />
    </>
  );
}
