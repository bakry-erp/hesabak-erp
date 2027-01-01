import { useState, type FormEvent } from "react";
import { KeyRound, Loader2, ShieldCheck } from "lucide-react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useAuthStore } from "@/store/authSlice";

export function PasswordChangeSection() {
  const changeOwnPassword = useAuthStore((state) => state.changeOwnPassword);
  const user = useAuthStore((state) => state.user);
  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [isSaving, setIsSaving] = useState(false);
  const isRequired = user?.must_change_password === 1;

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();

    if (newPassword.length < 6) {
      toast.error("كلمة المرور الجديدة يجب ألا تقل عن 6 أحرف");
      return;
    }
    if (newPassword !== confirmPassword) {
      toast.error("كلمتا المرور الجديدتان غير متطابقتين");
      return;
    }
    if (newPassword === currentPassword) {
      toast.error("اختر كلمة مرور مختلفة عن الحالية");
      return;
    }

    setIsSaving(true);
    try {
      await changeOwnPassword(currentPassword, newPassword, confirmPassword);
      setCurrentPassword("");
      setNewPassword("");
      setConfirmPassword("");
      toast.success("تم تغيير كلمة المرور بنجاح");
    } catch (error) {
      const message =
        error && typeof error === "object" && "message" in error
          ? String(error.message)
          : "تعذر تغيير كلمة المرور";
      toast.error(message);
    } finally {
      setIsSaving(false);
    }
  };

  return (
    <section className="space-y-5 rounded-2xl border border-border bg-card p-6 shadow-sm" dir="rtl">
      <div className="flex items-start gap-3">
        <div className="rounded-xl bg-primary/10 p-3 text-primary">
          {isRequired ? <ShieldCheck className="size-5" /> : <KeyRound className="size-5" />}
        </div>
        <div>
          <h2 className="text-lg font-semibold">
            {isRequired ? "تعيين كلمة مرور جديدة" : "تغيير كلمة المرور"}
          </h2>
          <p className="mt-1 text-sm leading-7 text-muted-foreground">
            {isRequired
              ? "هذه أول مرة تدخل فيها بهذا الحساب. غيّر كلمة المرور الافتراضية حتى تتمكن من استخدام البرنامج."
              : "غيّر كلمة مرور حسابك الشخصي. لن تتغير كلمات مرور باقي المستخدمين."}
          </p>
        </div>
      </div>

      <form className="grid gap-4 md:grid-cols-2" onSubmit={handleSubmit}>
        <label className="space-y-2 text-sm font-medium">
          <span>كلمة المرور الحالية</span>
          <Input
            dir="ltr"
            type="password"
            autoComplete="current-password"
            value={currentPassword}
            onChange={(event) => setCurrentPassword(event.target.value)}
            required
          />
        </label>
        <div className="hidden md:block" />
        <label className="space-y-2 text-sm font-medium">
          <span>كلمة المرور الجديدة</span>
          <Input
            dir="ltr"
            type="password"
            autoComplete="new-password"
            minLength={6}
            value={newPassword}
            onChange={(event) => setNewPassword(event.target.value)}
            required
          />
        </label>
        <label className="space-y-2 text-sm font-medium">
          <span>تأكيد كلمة المرور الجديدة</span>
          <Input
            dir="ltr"
            type="password"
            autoComplete="new-password"
            minLength={6}
            value={confirmPassword}
            onChange={(event) => setConfirmPassword(event.target.value)}
            required
          />
        </label>
        <div className="md:col-span-2">
          <p className="mb-3 text-xs text-muted-foreground">
            الحد الأدنى 6 أحرف. تُحفظ كلمة المرور مشفّرة داخل قاعدة SQLite المحلية.
          </p>
          <Button type="submit" disabled={isSaving}>
            {isSaving ? <Loader2 className="animate-spin" /> : <KeyRound />}
            {isSaving ? "جارٍ الحفظ..." : "حفظ كلمة المرور"}
          </Button>
        </div>
      </form>
    </section>
  );
}
