import type { LucideIcon } from "lucide-react";
import {
  BarChart3,
  Building,
  BookOpen,
  GitBranch,
  Landmark,
  UsersRound,
  Banknote,
  ReceiptText,
  ShieldCheck,
  Bell,
  LayoutDashboard,
  Package,
  Receipt,
  Settings,
  ShoppingCart,
  Truck,
  Users,
  Wallet,
  Warehouse,
} from "lucide-react";
import { NavLink } from "react-router-dom";

import { cn } from "@/lib/utils";
import { useAuthStore } from "@/store/authSlice";
import { useSettings } from "@/modules/settings/useSettings";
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
  {
    to: "/pos",
    label: "نقطة البيع",
    icon: ShoppingCart,
    primary: true,
    feature: "pos",
  },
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

  const visibleNavItems = navItems.filter(
    ({ feature }) => !feature || canAccess(feature),
  );

  return (
    <aside className="fixed inset-y-0 right-0 z-20 flex w-[240px] flex-col border-l border-sidebar-border bg-sidebar text-sidebar-foreground">
      <div className="border-b border-sidebar-border px-6 py-6">
        <div className="flex items-center gap-3">
          <span className="flex h-10 w-10 items-center justify-center rounded-xl bg-sidebar-primary/10 text-sidebar-primary">
            <BusinessIcon name={settings.shopIconName} className="h-6 w-6" />
          </span>
          <h1 className="min-w-0 text-xl font-semibold tracking-tight">
            {settings.shopName || "حسابك ERP"}
          </h1>
        </div>
        {user ? (
          <p className="mt-2 text-xs text-sidebar-foreground/70">
            {user.name} ·{" "}
            {user.role === "admin"
              ? "مدير"
              : user.role === "cashier"
                ? "كاشير"
                : "محاسب"}
          </p>
        ) : null}
      </div>

      <nav className="flex-1 space-y-2 overflow-y-auto px-4 py-6">
        {visibleNavItems.map(({ to, label, icon: Icon, primary, end }) => (
          <NavLink
            key={to}
            to={to}
            end={end}
            className={({ isActive }) =>
              cn(
                "relative flex items-center justify-between rounded-xl border px-4 py-3 text-sm font-medium transition-colors",
                primary
                  ? "border-transparent text-sidebar-primary hover:bg-sidebar-primary/8"
                  : "border-transparent text-sidebar-foreground/80 hover:bg-sidebar-accent hover:text-sidebar-accent-foreground",
                isActive &&
                  "border-sidebar-border bg-sidebar-accent font-semibold text-sidebar-accent-foreground shadow-sm before:absolute before:inset-y-2 before:right-0 before:w-1 before:rounded-full before:bg-sidebar-primary",
              )
            }
          >
            <span>{label}</span>
            <Icon className="h-4 w-4 shrink-0" />
          </NavLink>
        ))}
      </nav>

      <div className="border-t border-sidebar-border px-5 py-4">
        <p className="text-sm font-medium">{user?.name ?? "مستخدم النظام"}</p>
        <p className="mt-1 text-xs text-muted-foreground">
          {user?.username ?? "الفرع الرئيسي"}
        </p>
        <button
          type="button"
          className="mt-3 text-sm font-medium text-sidebar-primary transition-colors hover:text-sidebar-primary/80"
          onClick={logout}
        >
          تسجيل الخروج
        </button>
        <div className="mt-4 border-t border-sidebar-border/70 pt-3 text-center">
          <p className="text-[11px] text-muted-foreground">تطوير</p>
          <p className="text-xs font-semibold">Hossam Hamaki</p>
          <p dir="ltr" className="mt-1 text-xs text-muted-foreground">01105353506</p>
          <details className="mt-2 text-right">
            <summary className="cursor-pointer list-none text-center text-xs text-sidebar-primary hover:underline">
              الإصدار 0.1.0 · تفاصيل التحديث
            </summary>
            <div className="mt-2 rounded-lg bg-sidebar-accent/70 p-2 text-[11px] leading-5 text-sidebar-foreground/80">
              <p className="font-semibold">آخر تحديث على فرع التطوير</p>
              <p>تحسين حفظ الثيم عند إعادة التشغيل والتنقل.</p>
              <p>إضافة مكتبة أيقونات المنشآت وربطها بالإعدادات والقائمة الجانبية.</p>
              <p>إخفاء كلمة المرور الافتراضية من شاشة الدخول.</p>
            </div>
          </details>
        </div>
      </div>
    </aside>
  );
}
