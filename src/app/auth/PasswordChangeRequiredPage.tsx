import { LogOut } from "lucide-react";

import { Button } from "@/components/ui/button";
import { PasswordChangeSection } from "@/modules/settings/PasswordChangeSection";
import { useAuthStore } from "@/store/authSlice";

export function PasswordChangeRequiredPage() {
  const user = useAuthStore((state) => state.user);
  const logout = useAuthStore((state) => state.logout);

  return (
    <main className="flex min-h-screen items-center justify-center bg-background px-4 py-10" dir="rtl">
      <div className="w-full max-w-3xl space-y-5">
        <header className="text-center">
          <p className="text-sm font-semibold text-primary">حسابك ERP</p>
          <h1 className="mt-2 text-2xl font-bold">تأمين حساب المستخدم</h1>
          <p className="mt-2 text-sm text-muted-foreground">
            مرحباً {user?.name || user?.username}، يلزم تغيير كلمة المرور الافتراضية قبل فتح النظام.
          </p>
        </header>
        <PasswordChangeSection />
        <div className="text-center">
          <Button variant="ghost" type="button" onClick={logout}>
            <LogOut />
            تسجيل الخروج
          </Button>
        </div>
      </div>
    </main>
  );
}
