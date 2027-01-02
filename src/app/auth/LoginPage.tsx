import { useEffect, useMemo, useState, type FormEvent } from "react";
import {
  CheckCircle2, CircleAlert, Copy, Eye, EyeOff, KeyRound, LockKeyhole,
  LogIn, Network, ShieldCheck, UserRound, X,
} from "lucide-react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { parseAppError } from "@/modules/items/utils";
import { useAuthStore } from "@/store/authSlice";
import { invoke } from "@/shared/utils/invoke";
import { BusinessIcon } from "@/shared/components/BusinessIcon";

type LoginUserOption = {
  id: number;
  name: string;
  username: string;
  role: "admin" | "cashier" | "accountant";
};

type LicenseDeviceInfo = {
  installationId: string;
  deviceFingerprint: string;
  requestCode: string;
};

type LicenseStatus = {
  active: boolean;
  state: string;
  message: string;
  customerName: string | null;
  plan: string | null;
  planLabel: string | null;
  issuedAt: string | null;
  expiresAt: string | null;
  installationId: string;
};

const roleLabels: Record<LoginUserOption["role"], string> = {
  admin: "مدير النظام",
  cashier: "موظف مبيعات",
  accountant: "موظف حسابات",
};

function safeDate(value: string | null) {
  if (!value) return "دائم";
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? "غير محدد" : new Intl.DateTimeFormat("ar-EG", { dateStyle: "medium" }).format(date);
}

async function copyText(value: string) {
  if (!value) throw new Error("لا توجد بيانات لنسخها");
  try {
    await navigator.clipboard.writeText(value);
    return;
  } catch {
    const textarea = document.createElement("textarea");
    textarea.value = value;
    textarea.style.position = "fixed";
    textarea.style.opacity = "0";
    document.body.appendChild(textarea);
    textarea.focus();
    textarea.select();
    const copied = document.execCommand("copy");
    textarea.remove();
    if (!copied) throw new Error("تعذر النسخ تلقائيًا؛ حدد النص وانسخه يدويًا.");
  }
}

export function LoginPage() {
  const login = useAuthStore((state) => state.login);
  const [users, setUsers] = useState<LoginUserOption[]>([]);
  const [selectedUsername, setSelectedUsername] = useState("");
  const [isManualUsername, setIsManualUsername] = useState(false);
  const [userListError, setUserListError] = useState("");
  const [userListErrorCode, setUserListErrorCode] = useState("");
  const [usersLoadAttempt, setUsersLoadAttempt] = useState(0);
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [errorMessage, setErrorMessage] = useState("");
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [isLoading, setIsLoading] = useState(true);
  const [branding, setBranding] = useState({ shopName: "حسابك ERP", shopIconName: "store" });
  const [deviceInfo, setDeviceInfo] = useState<LicenseDeviceInfo | null>(null);
  const [licenseStatus, setLicenseStatus] = useState<LicenseStatus | null>(null);
  const [licenseDeviceError, setLicenseDeviceError] = useState("");
  const [activationOpen, setActivationOpen] = useState(false);
  const [activationCode, setActivationCode] = useState("");
  const [activationError, setActivationError] = useState("");
  const [isActivating, setIsActivating] = useState(false);
  const [copiedField, setCopiedField] = useState("");

  const selectedUser = useMemo(
    () => users.find((user) => user.username === selectedUsername) ?? null,
    [users, selectedUsername],
  );

  useEffect(() => {
    let active = true;
    setIsLoading(true);
    setUserListError("");
    setUserListErrorCode("");
    void Promise.allSettled([
      invoke<{ shop_name: string; shop_icon_name: string }>("get_public_branding", undefined, { toast: false }),
      invoke<LoginUserOption[]>("list_login_users", undefined, { toast: false }),
      invoke<LicenseStatus>("get_local_license_status", undefined, { toast: false }),
      invoke<LicenseDeviceInfo>("get_local_license_device_info", undefined, { toast: false }),
    ]).then(([brandResult, usersResult, licenseResult, deviceResult]) => {
      if (!active) return;
      if (brandResult.status === "fulfilled") {
        setBranding({
          shopName: brandResult.value.shop_name || "حسابك ERP",
          shopIconName: brandResult.value.shop_icon_name || "store",
        });
      }
      if (usersResult.status === "fulfilled") {
        const activeUsers = usersResult.value ?? [];
        setUsers(activeUsers);
        const preferred = activeUsers.find((user) => user.role === "admin") ?? activeUsers[0];
        setSelectedUsername(preferred?.username ?? "admin");
        setIsManualUsername(activeUsers.length === 0);
        if (activeUsers.length === 0) {
          setUserListError("لم يتم العثور على حسابات نشطة في قاعدة البيانات المحلية. يمكنك إدخال اسم المستخدم يدويًا، وسيظل التحقق من كلمة المرور إلزاميًا.");
        }
      } else {
        const listError = parseAppError(usersResult.reason);
        setUsers([]);
        setSelectedUsername("admin");
        setIsManualUsername(true);
        setUserListError(listError.message_ar || "تعذر تحميل قائمة المستخدمين المحلية. يمكنك إدخال اسم المستخدم يدويًا.");
        setUserListErrorCode(listError.code || "LOGIN_USERS_UNAVAILABLE");
      }
      if (licenseResult.status === "fulfilled") setLicenseStatus(licenseResult.value);
      if (deviceResult.status === "fulfilled") {
        setDeviceInfo(deviceResult.value);
        setLicenseDeviceError("");
      } else {
        setLicenseDeviceError(parseAppError(deviceResult.reason).message_ar || "تعذر تجهيز بصمة هذا الجهاز. افتح نسخة Windows المثبتة.");
      }
      setIsLoading(false);
    });
    return () => { active = false; };
  }, [usersLoadAttempt]);

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setErrorMessage("");
    if (!selectedUsername.trim()) {
      setErrorMessage("أدخل اسم المستخدم أو اختر حسابًا من القائمة.");
      return;
    }
    if (!password.trim()) {
      setErrorMessage("أدخل كلمة المرور.");
      return;
    }
    try {
      setIsSubmitting(true);
      await login(selectedUsername, password);
    } catch (error) {
      const appError = parseAppError(error);
      setErrorMessage(
        appError.code === "INVALID_CREDENTIALS"
          ? "كلمة المرور غير صحيحة لهذا المستخدم."
          : appError.message_ar,
      );
    } finally {
      setIsSubmitting(false);
    }
  };

  const handleActivate = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setActivationError("");
    if (!activationCode.trim()) {
      setActivationError("أدخل كود التفعيل BKRY1 كاملًا.");
      return;
    }
    try {
      setIsActivating(true);
      const result = await invoke<LicenseStatus>(
        "activate_local_license",
        { token: activationCode.trim() },
        { toast: false },
      );
      if (!result.active) {
        setActivationError(result.message);
        return;
      }
      setLicenseStatus(result);
      setActivationCode("");
      setActivationOpen(false);
    } catch (error) {
      setActivationError(parseAppError(error).message_ar || "تعذر تفعيل الاشتراك.");
    } finally {
      setIsActivating(false);
    }
  };

  const copyDeviceField = async (label: string, value: string) => {
    try {
      await copyText(value);
      setCopiedField(label);
      window.setTimeout(() => setCopiedField(""), 1800);
    } catch (error) {
      setActivationError(error instanceof Error ? error.message : "تعذر نسخ البيانات.");
    }
  };

  const openActivation = () => {
    setActivationError("");
    setActivationCode("");
    setActivationOpen(true);
  };

  return (
    <main
      dir="rtl"
      className="relative flex min-h-screen items-center justify-center overflow-y-auto bg-background px-4 py-8 text-foreground"
    >
      <div className="pointer-events-none absolute inset-0 opacity-40 [background-image:radial-gradient(var(--border)_1px,transparent_1px)] [background-size:24px_24px]" />
      <section className="relative z-10 my-auto w-full max-w-[520px] rounded-[28px] border border-primary/25 bg-card/95 p-6 shadow-[0_26px_80px_rgba(12,24,44,0.16)] backdrop-blur sm:p-9">
        <header className="mb-7 text-center">
          <div className="mx-auto mb-4 flex size-[74px] items-center justify-center rounded-2xl border border-primary/25 bg-primary/10 shadow-sm">
            <BusinessIcon name={branding.shopIconName} className="size-11" />
          </div>
          <h1 className="text-3xl font-extrabold tracking-tight text-primary sm:text-4xl">
            {branding.shopName}
          </h1>
          <p className="mt-2 text-sm text-muted-foreground">
            نظام إدارة الحسابات والمعرض
          </p>
          <div className="mt-4 space-y-1 text-xs text-muted-foreground">
            <p className="font-bold text-foreground">Hossam Hamaki</p>
            <p>الدعم الفني: <span dir="ltr" className="font-semibold">01105353506</span></p>
          </div>
        </header>

        <form className="space-y-4" noValidate onSubmit={handleSubmit}>
          <label className="block space-y-2">
            <span className="flex items-center gap-2 text-sm font-semibold">
              <Network className="size-4 text-primary" />
              طريقة الاتصال
            </span>
            <select
              value="local"
              disabled
              className="h-12 w-full rounded-xl border border-primary/25 bg-background px-3 text-sm font-medium text-foreground outline-none"
            >
              <option value="local">تشغيل محلي على هذا الجهاز</option>
            </select>
          </label>

          <label className="block space-y-2">
            <span className="flex items-center gap-2 text-sm font-semibold">
              <UserRound className="size-4 text-primary" />
              {isManualUsername ? "اسم المستخدم" : "اختر المستخدم الذي تريد الدخول به"}
            </span>
            {isManualUsername ? (
              <Input
                dir="ltr"
                type="text"
                autoComplete="username"
                value={selectedUsername}
                placeholder="مثال: admin"
                onChange={(event) => setSelectedUsername(event.target.value)}
                disabled={isLoading || isSubmitting}
                className="h-12 rounded-xl border-primary/25 bg-background"
              />
            ) : (
              <select
                value={selectedUsername}
                onChange={(event) => setSelectedUsername(event.target.value)}
                disabled={isLoading || users.length === 0}
                className="h-12 w-full rounded-xl border border-primary/25 bg-background px-3 text-sm text-foreground outline-none focus:border-primary focus:ring-2 focus:ring-primary/20"
              >
                {users.map((user) => (
                  <option key={user.id} value={user.username}>
                    {user.name} — {roleLabels[user.role] ?? user.role}
                  </option>
                ))}
              </select>
            )}
            {selectedUser && !isManualUsername ? (
              <p className="text-xs text-muted-foreground">
                اسم الدخول: <span dir="ltr" className="font-semibold">{selectedUser.username}</span>
              </p>
            ) : null}
          </label>

          {userListError ? (
            <div role="status" className="rounded-xl border border-amber-500/30 bg-amber-500/10 px-3 py-3 text-sm text-foreground">
              <p className="leading-6">{userListError}</p>
              {userListErrorCode ? (
                <p className="mt-1 text-xs text-muted-foreground">
                  رمز التشخيص: <span dir="ltr" className="font-semibold">{userListErrorCode}</span>
                </p>
              ) : null}
              <p className="mt-1 text-xs text-muted-foreground">
                الدخول اليدوي لا يتجاوز فحص الحساب النشط وكلمة المرور داخل SQLite.
              </p>
              <Button
                type="button"
                variant="outline"
                className="mt-3 h-9 rounded-lg"
                disabled={isLoading}
                onClick={() => setUsersLoadAttempt((attempt) => attempt + 1)}
              >
                {isLoading ? "جاري إعادة التحميل..." : "إعادة تحميل قائمة المستخدمين"}
              </Button>
            </div>
          ) : null}

          <label className="block space-y-2">
            <span className="flex items-center gap-2 text-sm font-semibold">
              <LockKeyhole className="size-4 text-primary" />
              كلمة المرور
            </span>
            <div className="relative">
              <Input
                dir="rtl"
                type={showPassword ? "text" : "password"}
                autoComplete="current-password"
                value={password}
                placeholder="أدخل كلمة المرور..."
                onChange={(event) => setPassword(event.target.value)}
                className="h-12 rounded-xl border-primary/25 bg-background pl-12"
              />
              <button
                type="button"
                aria-label={showPassword ? "إخفاء كلمة المرور" : "إظهار كلمة المرور"}
                onClick={() => setShowPassword((current) => !current)}
                className="absolute left-3 top-1/2 -translate-y-1/2 text-muted-foreground hover:text-primary"
              >
                {showPassword ? <EyeOff className="size-4" /> : <Eye className="size-4" />}
              </button>
            </div>
          </label>

          {errorMessage ? (
            <p className="rounded-xl border border-destructive/25 bg-destructive/10 px-3 py-2 text-sm text-destructive">
              {errorMessage}
            </p>
          ) : null}

          <Button className="h-13 w-full rounded-xl text-base font-bold" type="submit" disabled={isSubmitting || isLoading || !selectedUsername}>
            <LogIn className="size-5" />
            {isSubmitting ? "جاري التحقق..." : "تسجيل الدخول للنظام"}
          </Button>
        </form>

        <div className="mt-5 rounded-xl border border-primary/20 bg-primary/[0.045] p-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              {licenseStatus?.active ? (
                <CheckCircle2 className="size-4 text-emerald-600" />
              ) : (
                <CircleAlert className="size-4 text-amber-600" />
              )}
              <span className="text-sm font-semibold">
                {licenseStatus?.active ? "الاشتراك المحلي مفعل" : "الاشتراك المحلي غير مفعل"}
              </span>
            </div>
            {licenseStatus?.active ? (
              <span className="text-xs text-muted-foreground">
                {licenseStatus.planLabel || licenseStatus.plan} · {safeDate(licenseStatus.expiresAt)}
              </span>
            ) : null}
          </div>
          <p className="mt-1 text-xs leading-6 text-muted-foreground">
            {licenseStatus?.message ?? "يتم التحقق من حالة الاشتراك المحلي على هذا الجهاز."}
          </p>
        </div>

        <Button type="button" variant="outline" className="mt-4 h-11 w-full rounded-xl border-primary/30" onClick={openActivation}>
          <KeyRound className="size-4 text-primary" />
          تفعيل الاشتراك المحلي
        </Button>
        <p className="mt-5 text-center text-[11px] leading-5 text-muted-foreground">
          يعمل حسابك ERP محليًا باستخدام قاعدة SQLite على هذا الجهاز.
        </p>
      </section>

      {activationOpen ? (
        <div className="fixed inset-0 z-50 flex items-center justify-center overflow-y-auto bg-black/65 p-4">
          <section
            role="dialog"
            aria-modal="true"
            aria-labelledby="activation-title"
            className="my-auto w-full max-w-[680px] rounded-3xl border border-primary/25 bg-card p-5 text-foreground shadow-2xl sm:p-7"
          >
            <header className="mb-5 flex items-start justify-between gap-4">
              <div>
                <div className="mb-3 flex size-12 items-center justify-center rounded-xl bg-primary/10 text-primary">
                  <KeyRound className="size-7" />
                </div>
                <h2 id="activation-title" className="text-2xl font-bold">تفعيل النسخة الكاملة — {branding.shopName}</h2>
                <p className="mt-2 text-sm text-muted-foreground">استخدم نفس مولد أكواد Bakry ERP واختر «حسابك ERP» لإصدار الكود.</p>
              </div>
              <Button type="button" variant="ghost" size="icon" aria-label="إغلاق" onClick={() => setActivationOpen(false)}>
                <X className="size-5" />
              </Button>
            </header>

            <div className="space-y-4">
              {deviceInfo ? (
                <>
                  <div className="rounded-xl border bg-muted/30 p-3">
                    <div className="mb-2 flex items-center justify-between gap-3">
                      <span className="text-sm font-semibold">Installation ID — معرّف التثبيت</span>
                      <Button type="button" size="sm" variant="outline" onClick={() => void copyDeviceField("installation", deviceInfo.installationId)}>
                        <Copy className="size-3" /> {copiedField === "installation" ? "تم النسخ" : "نسخ"}
                      </Button>
                    </div>
                    <p dir="ltr" className="break-all font-mono text-xs text-muted-foreground">{deviceInfo.installationId}</p>
                  </div>
                  <div className="rounded-xl border bg-muted/30 p-3">
                    <div className="mb-2 flex items-center justify-between gap-3">
                      <span className="text-sm font-semibold">بصمة جهاز Windows — SHA-256</span>
                      <Button type="button" size="sm" variant="outline" onClick={() => void copyDeviceField("fingerprint", deviceInfo.deviceFingerprint)}>
                        <Copy className="size-3" /> {copiedField === "fingerprint" ? "تم النسخ" : "نسخ"}
                      </Button>
                    </div>
                    <p dir="ltr" className="break-all font-mono text-xs text-muted-foreground">{deviceInfo.deviceFingerprint}</p>
                  </div>
                  <div className="rounded-xl border bg-muted/30 p-3">
                    <div className="mb-2 flex items-center justify-between gap-3">
                      <span className="text-sm font-semibold">كود طلب الجهاز</span>
                      <Button type="button" size="sm" variant="outline" onClick={() => void copyDeviceField("request", deviceInfo.requestCode)}>
                        <Copy className="size-3" /> {copiedField === "request" ? "تم النسخ" : "نسخ"}
                      </Button>
                    </div>
                    <p dir="ltr" className="break-all font-mono text-xs text-muted-foreground">{deviceInfo.requestCode}</p>
                  </div>
                </>
              ) : (
                <div className="rounded-xl border border-destructive/25 bg-destructive/5 p-3 text-sm text-destructive">
                  {licenseDeviceError || "تعذر تجهيز بصمة Windows. افتح نسخة Windows المثبتة."}
                </div>
              )}

              <form className="space-y-3" onSubmit={handleActivate}>
                <label className="block space-y-2">
                  <span className="text-sm font-semibold">كود التفعيل BKRY1</span>
                  <textarea
                    dir="ltr"
                    value={activationCode}
                    onChange={(event) => setActivationCode(event.target.value)}
                    placeholder="ألصق كود التفعيل الصادر من مولد Bakry..."
                    className="min-h-28 w-full rounded-xl border border-primary/25 bg-background p-3 font-mono text-xs outline-none focus:border-primary focus:ring-2 focus:ring-primary/20"
                  />
                </label>
                {activationError ? (
                  <p className="rounded-lg border border-destructive/25 bg-destructive/10 p-3 text-sm text-destructive">{activationError}</p>
                ) : null}
                <div className="flex flex-wrap justify-end gap-2">
                  <Button type="button" variant="outline" onClick={() => setActivationOpen(false)}>إلغاء</Button>
                  <Button type="submit" disabled={isActivating || !deviceInfo || !activationCode.trim()}>
                    <ShieldCheck className="size-4" />
                    {isActivating ? "جارٍ التحقق والتفعيل..." : "تفعيل النسخة الكاملة"}
                  </Button>
                </div>
              </form>
            </div>
          </section>
        </div>
      ) : null}
    </main>
  );
}
