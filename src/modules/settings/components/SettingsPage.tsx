import { useEffect, useMemo, useState } from "react";
import { ChevronDown, ChevronUp, Loader2, Printer, Save } from "lucide-react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { parseAppError } from "@/modules/items/utils";
import { BackupSection } from "@/modules/settings/BackupSection";
import { NotificationSettingsSection } from "@/modules/settings/NotificationSettingsSection";
import { LocalRuntimeStatus } from "@/modules/settings/LocalRuntimeStatus";
import { printHtml } from "@/shared/utils/printHtml";
import { tabLabels } from "@/modules/settings/constants";
import {
  Field,
  ReceiptSizeOption,
  Section,
  ToggleField,
} from "@/modules/settings/components/SettingPrimitives";
import { usePrintersQuery } from "@/modules/settings/hooks";
import type { TabId } from "@/modules/settings/types";
import { applyUiTheme } from "@/shared/utils/theme";
import { BusinessIcon, businessIcons } from "@/shared/components/BusinessIcon";
import UsersManagement from "@/modules/settings/users";
import { PasswordChangeSection } from "@/modules/settings/PasswordChangeSection";
import { useAuthStore } from "@/store/authSlice";

import { type SettingsValues, useSettings } from "../useSettings";

function AdminSettingsPage() {
  const canAccessUsers = useAuthStore((state) => state.canAccess("users"));
  const [activeTab, setActiveTab] = useState<TabId>("shop");
  const [showBusinessIconLibrary, setShowBusinessIconLibrary] = useState(false);
  const { settings, setSettings, isLoading, isReady, isSaving, saveSettings } =
    useSettings();

  const availableTabs = useMemo<TabId[]>(() => {
    const tabs: TabId[] = ["shop", "printing", "invoices"];
    if (canAccessUsers) {
      tabs.push("users");
    }
    tabs.push("backup", "notifications", "password");
    return tabs;
  }, [canAccessUsers]);

  useEffect(() => {
    // Do not apply the in-memory defaults while SQLite settings are still loading.
    // The cached theme is already applied by App during startup.
    if (isReady) applyUiTheme(settings.theme);
  }, [settings.theme, isReady]);

  useEffect(() => {
    if (!availableTabs.includes(activeTab)) {
      setActiveTab(availableTabs[0]);
    }
  }, [activeTab, availableTabs]);

  const printersQuery = usePrintersQuery();

  useEffect(() => {
    if (printersQuery.error) {
      toast.error(parseAppError(printersQuery.error).message_ar);
    }
  }, [printersQuery.error]);

  const saveCurrentSettings = async () => {
    if (!settings.shopName.trim()) {
      toast.error("اسم المحل مطلوب");
      return;
    }

    await saveSettings(settings);
  };

  const handleSettingChange = <K extends keyof SettingsValues>(
    key: K,
    value: SettingsValues[K],
  ) => {
    setSettings((current) => ({ ...current, [key]: value }));
  };

  const handlePrintTest = () => {
    const html = `<!DOCTYPE html><html dir="rtl" lang="ar"><head><meta charset="utf-8"><title>طباعة تجريبية</title><style>body{font-family:'Segoe UI',Tahoma,Arial;padding:20px;margin:0;direction:rtl;text-align:center}.header{margin-bottom:16px}.header h1{margin:0;font-size:20px}.line{border-top:1px dashed #333;margin:12px 0}.item{display:flex;justify-content:space-between;padding:4px 0;font-size:13px}.total{font-weight:bold;font-size:15px;border-top:2px solid #333;padding-top:6px;margin-top:4px}.footer{margin-top:16px;font-size:12px;color:#888}</style></head><body><div class="header"><h1>${settings.shopName || "صفقة"}</h1><p>${settings.shopAddress || ""}</p><p>${settings.shopPhone || ""}</p><hr class="line"><p>طباعة تجريبية</p><p>${new Date().toLocaleDateString("ar-EG")}</p><hr class="line"><div class="item"><span>صنف تجريبي 1</span><span>١٠٫٠٠ ج.م</span></div><div class="item"><span>صنف تجريبي 2</span><span>٢٥٫٥٠ ج.م</span></div><hr class="line"><div class="total"><span>الإجمالي</span><span>٣٥٫٥٠ ج.م</span></div><div class="footer">شكراً لزيارتكم — طباعة تجريبية</div></body></html>`;
    printHtml(html);
    toast.success("تم إرسال طباعة تجريبية");
  };

  const selectedPrinter =
    settings.defaultPrinter || printersQuery.data?.[0] || "";

  useEffect(() => {
    if (!settings.defaultPrinter && selectedPrinter) {
      handleSettingChange("defaultPrinter", selectedPrinter);
    }
  }, [selectedPrinter]);

  return (
    <div className="space-y-6 p-6">
      <header className="relative overflow-hidden rounded-3xl border border-border/70 bg-card px-6 py-5 shadow-sm">
        <p className="text-xs font-semibold uppercase tracking-[0.35em] text-muted-foreground">
          الإعدادات
        </p>
        <h1 className="mt-2 text-3xl font-semibold tracking-tight">
          إعدادات التطبيق
        </h1>
        <p className="mt-2 max-w-3xl text-sm text-muted-foreground">
          اضبط بيانات المحل والطباعة والفواتير والنسخ الاحتياطي من مكان واحد، مع
          حفظ مباشر في قاعدة البيانات.
        </p>
      </header>

      <LocalRuntimeStatus />

      <div className="flex flex-wrap gap-2 rounded-2xl border bg-card p-2">
        {availableTabs.map((tabId) => {
          const isActive = activeTab === tabId;

          return (
            <Button
              key={tabId}
              type="button"
              variant={isActive ? "default" : "outline"}
              className="rounded-xl"
              onClick={() => setActiveTab(tabId)}
            >
              {tabLabels[tabId]}
            </Button>
          );
        })}
      </div>

      {activeTab === "shop" ? (
        <Section
          title="معلومات المحل"
          action={
            <Button
              onClick={() => void saveCurrentSettings()}
              disabled={isLoading || isSaving}
            >
              {isSaving ? <Loader2 className="animate-spin" /> : <Save />}
              حفظ التغييرات
            </Button>
          }
        >
          <div className="grid gap-4 md:grid-cols-2">
            <Field
              label="اسم المحل *"
              value={settings.shopName}
              onChange={(value) => handleSettingChange("shopName", value)}
            />
            <Field
              label="رقم الهاتف"
              value={settings.shopPhone}
              onChange={(value) => handleSettingChange("shopPhone", value)}
            />
            <Field
              label="العنوان"
              value={settings.shopAddress}
              onChange={(value) => handleSettingChange("shopAddress", value)}
              className="md:col-span-2"
            />

            <div className="space-y-3 md:col-span-2">
              <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-primary/20 bg-muted/20 p-3">
                <div className="flex min-w-0 items-center gap-3">
                  <span className="flex size-12 items-center justify-center rounded-xl border bg-card shadow-sm">
                    <BusinessIcon name={settings.shopIconName} className="size-7" />
                  </span>
                  <span className="min-w-0">
                    <span className="block text-sm font-semibold">أيقونة المنشأة</span>
                    <span className="mt-1 block text-xs text-muted-foreground">
                      {businessIcons.find((entry) => entry.name === settings.shopIconName)?.label ?? "متجر"}
                    </span>
                  </span>
                </div>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  aria-expanded={showBusinessIconLibrary}
                  onClick={() => setShowBusinessIconLibrary((current) => !current)}
                >
                  {showBusinessIconLibrary ? <ChevronUp className="size-4" /> : <ChevronDown className="size-4" />}
                  {showBusinessIconLibrary ? "إخفاء الأيقونات" : "إظهار الأيقونات"}
                </Button>
              </div>
              {showBusinessIconLibrary ? (
                <div className="grid grid-cols-4 gap-2 rounded-xl border bg-muted/10 p-3 sm:grid-cols-6 md:grid-cols-8">
                  {businessIcons.map(({ name, label, icon: Icon }, index) => {
                    const colors = ["#d59b25", "#2563eb", "#0d9488", "#7c3aed", "#ea580c", "#0891b2", "#16a34a", "#db2777", "#4f46e5", "#b45309", "#0284c7", "#65a30d"];
                    const color = colors[index % colors.length];
                    return (
                      <button
                        key={name}
                        type="button"
                        title={label}
                        aria-label={label}
                        aria-pressed={settings.shopIconName === name}
                        onClick={() => handleSettingChange("shopIconName", name)}
                        className={`flex min-h-16 flex-col items-center justify-center gap-1 rounded-xl border p-2 text-xs transition-colors hover:bg-accent ${settings.shopIconName === name ? "border-primary bg-primary/10 ring-2 ring-primary/20" : "border-border bg-card"}`}
                      >
                        <span className="flex size-9 items-center justify-center rounded-lg" style={{ color, backgroundColor: `${color}18` }}>
                          <Icon className="size-5" />
                        </span>
                        <span>{label}</span>
                      </button>
                    );
                  })}
                </div>
              ) : null}
              <p className="text-xs text-muted-foreground">مكتبة أيقونات ملونة مدمجة داخل البرنامج. اضغط «إظهار الأيقونات» لفتحها، واضغط مرة أخرى لإخفائها.</p>
            </div>
            <label className="space-y-2 text-right md:col-span-2">
              <span className="block text-sm font-medium text-foreground">
                ثيم واجهة البرنامج
              </span>
              <Select
                value={settings.theme}
                onValueChange={(value) => handleSettingChange("theme", value as SettingsValues["theme"])}
              >
                <SelectTrigger dir="rtl" className="h-10 w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent dir="rtl">
                  <SelectItem value="light">الأبيض مع الذهبي (White / Gold)</SelectItem>
                  <SelectItem value="dark">الأسود الداكن (Dark)</SelectItem>
                  <SelectItem value="bluegold">الأزرق والذهبي (Blue / Gold)</SelectItem>
                </SelectContent>
              </Select>
              <p className="text-xs leading-5 text-muted-foreground">
                يتغير شكل الواجهة فوراً، ويُحفظ الاختيار في قاعدة البيانات عند الضغط على حفظ التغييرات.
              </p>
            </label>
          </div>
        </Section>
      ) : null}

      {activeTab === "printing" ? (
        <Section
          title="الطباعة"
          action={
            <div className="flex flex-wrap gap-2">
              <Button
                type="button"
                variant="outline"
                onClick={() => void handlePrintTest()}
                disabled={isLoading || isSaving || printersQuery.isLoading}
              >
                <Printer />
                طباعة تجريبية
              </Button>
              <Button
                onClick={() => void saveCurrentSettings()}
                disabled={isLoading || isSaving}
              >
                {isSaving ? <Loader2 className="animate-spin" /> : <Save />}
                حفظ
              </Button>
            </div>
          }
        >
          <div className="grid gap-4 md:grid-cols-2">
            <label className="space-y-2 text-right md:col-span-2">
              <span className="block text-sm font-medium text-foreground">
                الطابعة الافتراضية
              </span>
              <Select
                value={settings.defaultPrinter || "none"}
                onValueChange={(value) =>
                  handleSettingChange("defaultPrinter", value === "none" ? "" : value)
                }
                disabled={printersQuery.isLoading}
              >
                <SelectTrigger dir="rtl" className="h-10 w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent dir="rtl">
                  <SelectItem value="none">بدون</SelectItem>
                  {printersQuery.data?.map((printer) => (
                    <SelectItem key={printer} value={printer}>
                      {printer}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </label>

            <div className="space-y-3 md:col-span-2">
              <span className="block text-sm font-medium text-foreground">
                حجم الفاتورة
              </span>
              <div className="grid gap-3 sm:grid-cols-2">
                <ReceiptSizeOption
                  label="كاملة (80mm)"
                  value="full"
                  checked={settings.receiptSize === "full"}
                  onChange={() => handleSettingChange("receiptSize", "full")}
                />
                <ReceiptSizeOption
                  label="مصغرة (58mm)"
                  value="mini"
                  checked={settings.receiptSize === "mini"}
                  onChange={() => handleSettingChange("receiptSize", "mini")}
                />
              </div>
            </div>

            <div className="space-y-3 md:col-span-2">
              <span className="block text-sm font-medium text-foreground">
                إظهار على الإيصال
              </span>
              <div className="grid gap-3 rounded-xl border bg-muted/20 p-4 md:grid-cols-2">
                <ToggleField
                  label="إظهار اسم المحل"
                  checked={settings.showShopNameOnReceipt}
                  onChange={(checked) =>
                    handleSettingChange("showShopNameOnReceipt", checked)
                  }
                />
                <ToggleField
                  label="إظهار العنوان"
                  checked={settings.showShopAddressOnReceipt}
                  onChange={(checked) =>
                    handleSettingChange("showShopAddressOnReceipt", checked)
                  }
                />
                <ToggleField
                  label="إظهار رقم الهاتف"
                  checked={settings.showShopPhoneOnReceipt}
                  onChange={(checked) =>
                    handleSettingChange("showShopPhoneOnReceipt", checked)
                  }
                />
                <ToggleField
                  label="إظهار رسالة الشكر"
                  checked={settings.showThankYouOnReceipt}
                  onChange={(checked) =>
                    handleSettingChange("showThankYouOnReceipt", checked)
                  }
                />
              </div>
            </div>

            <Field
              label="رسالة الشكر"
              value={settings.receiptThankYouMessage}
              onChange={(value) =>
                handleSettingChange("receiptThankYouMessage", value)
              }
              className="md:col-span-2"
            />
          </div>
        </Section>
      ) : null}

      {activeTab === "invoices" ? (
        <Section
          title="الفواتير"
          action={
            <Button
              onClick={() => void saveCurrentSettings()}
              disabled={isLoading || isSaving}
            >
              {isSaving ? <Loader2 className="animate-spin" /> : <Save />}
              حفظ
            </Button>
          }
        >
          <div className="grid gap-4 md:grid-cols-2">
            <Field
              label="بادئة فاتورة البيع"
              value={settings.invoicePrefix}
              onChange={(value) => handleSettingChange("invoicePrefix", value)}
            />
            <Field
              label="بادئة فاتورة الشراء"
              value={settings.purchasePrefix}
              onChange={(value) => handleSettingChange("purchasePrefix", value)}
            />
            <Field
              label="بادئة المرتجعات"
              value={settings.returnPrefix}
              onChange={(value) => handleSettingChange("returnPrefix", value)}
            />
            <Field
              label="نسبة الضريبة %"
              type="number"
              value={String(settings.taxPercent)}
              onChange={(value) =>
                handleSettingChange("taxPercent", Number(value || 0))
              }
            />
            <ToggleField
              label="تنبيه المخزون المنخفض"
              checked={settings.lowStockAlert}
              onChange={(checked) =>
                handleSettingChange("lowStockAlert", checked)
              }
            />
          </div>
        </Section>
      ) : null}

      {activeTab === "users" && canAccessUsers ? <UsersManagement /> : null}

      {activeTab === "password" ? <PasswordChangeSection /> : null}

      {activeTab === "backup" ? <BackupSection /> : null}

      {activeTab === "notifications" ? <NotificationSettingsSection /> : null}

   </div>
  );
}


function PasswordOnlySettingsPage() {
  return (
    <div className="space-y-6 p-6" dir="rtl">
      <header>
        <p className="text-xs font-semibold uppercase tracking-[0.3em] text-muted-foreground">
          حساب المستخدم
        </p>
        <h1 className="mt-2 text-3xl font-semibold tracking-tight">إعدادات حسابي</h1>
        <p className="mt-2 text-sm text-muted-foreground">
          غيّر كلمة مرور حسابك دون التأثير على حسابات المستخدمين الآخرين.
        </p>
      </header>
      <PasswordChangeSection />
    </div>
  );
}

export default function SettingsPage() {
  const isAdmin = useAuthStore((state) => state.hasRole("admin"));
  return isAdmin ? <AdminSettingsPage /> : <PasswordOnlySettingsPage />;
}
