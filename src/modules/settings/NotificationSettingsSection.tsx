import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { BellRing, Loader2, Save, Volume2 } from "lucide-react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { SectionCard } from "@/shared/components/SectionCard";
import {
  defaultNotificationPreferences,
  getNotificationPreferences,
  notificationKeys,
  saveNotificationPreferences,
  type NotificationPreferences,
} from "@/modules/notifications/api";
import { playNotificationSound } from "@/modules/notifications/sound";

const soundOptions = [
  { value: "bell", label: "جرس واضح" },
  { value: "soft", label: "نغمة هادئة" },
  { value: "urgent", label: "تنبيه عاجل" },
  { value: "cash", label: "نغمة مالية" },
  { value: "success", label: "نغمة نجاح" },
] as const;

const categories: Array<{
  key: keyof NotificationPreferences;
  label: string;
  description: string;
}> = [
  { key: "lowStockEnabled", label: "انخفاض المخزون", description: "تنبيه عند وصول رصيد الصنف إلى الحد الأدنى أو أقل." },
  { key: "salesEnabled", label: "المبيعات", description: "إشعارات أحداث وفواتير المبيعات." },
  { key: "purchasesEnabled", label: "المشتريات", description: "إشعارات أحداث وفواتير المشتريات." },
  { key: "financeEnabled", label: "المالية والخزينة", description: "إشعارات الحركات والأحداث المالية." },
  { key: "sessionEventsEnabled", label: "الورديات", description: "تنبيه عند بدء الوردية أو إغلاقها." },
  { key: "systemEnabled", label: "النظام", description: "التنبيهات العامة والتحذيرات." },
];

function Toggle({
  checked,
  onChange,
  disabled = false,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={`relative h-6 w-11 rounded-full transition-colors disabled:opacity-50 ${checked ? "bg-primary" : "bg-muted-foreground/30"}`}
    >
      <span className={`absolute top-0.5 size-5 rounded-full bg-white shadow transition-transform ${checked ? "translate-x-5" : "translate-x-0.5"}`} />
    </button>
  );
}

export function NotificationSettingsSection() {
  const queryClient = useQueryClient();
  const query = useQuery({
    queryKey: notificationKeys.preferences,
    queryFn: getNotificationPreferences,
  });
  const [preferences, setPreferences] = useState<NotificationPreferences>(defaultNotificationPreferences);

  useEffect(() => {
    if (query.data) setPreferences(query.data);
  }, [query.data]);

  const mutation = useMutation({
    mutationFn: saveNotificationPreferences,
    onSuccess: async (saved) => {
      setPreferences(saved);
      queryClient.setQueryData(notificationKeys.preferences, saved);
      await queryClient.invalidateQueries({ queryKey: notificationKeys.preferences });
      toast.success("تم حفظ إعدادات الإشعارات محليًا");
    },
    onError: () => toast.error("تعذر حفظ إعدادات الإشعارات"),
  });

  const change = <K extends keyof NotificationPreferences>(
    key: K,
    value: NotificationPreferences[K],
  ) => setPreferences((current) => ({ ...current, [key]: value }));

  return (
    <div className="space-y-5">
      <SectionCard title="التشغيل والتحكم العام" withHeaderBorder>
        {query.isLoading ? (
          <div className="flex items-center gap-2 py-6 text-sm text-muted-foreground">
            <Loader2 className="size-4 animate-spin" /> جاري تحميل إعدادات الإشعارات...
          </div>
        ) : (
          <div className="space-y-4">
            <div className="flex items-center justify-between gap-4 rounded-xl border p-4">
              <div>
                <p className="font-semibold">تشغيل مركز الإشعارات</p>
                <p className="mt-1 text-sm text-muted-foreground">إيقاف هذا الخيار يمنع إنشاء وعرض التنبيهات الجديدة.</p>
              </div>
              <Toggle checked={preferences.enabled} onChange={(value) => change("enabled", value)} />
            </div>
            <div className="flex items-center justify-between gap-4 rounded-xl border p-4">
              <div>
                <p className="font-semibold">تشغيل صوت الإشعارات</p>
                <p className="mt-1 text-sm text-muted-foreground">يمكن إبقاء الإشعارات ظاهرة مع كتم الصوت.</p>
              </div>
              <Toggle checked={preferences.soundEnabled} onChange={(value) => change("soundEnabled", value)} disabled={!preferences.enabled} />
            </div>
            <div className="grid gap-4 md:grid-cols-2">
              <label className="space-y-2 text-sm">
                <span className="font-medium">نغمة الإشعار الافتراضية</span>
                <select
                  value={preferences.sound}
                  onChange={(event) => change("sound", event.target.value as NotificationPreferences["sound"])}
                  disabled={!preferences.enabled || !preferences.soundEnabled}
                  className="h-10 w-full rounded-lg border bg-background px-3"
                >
                  {soundOptions.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}
                </select>
              </label>
              <label className="space-y-2 text-sm">
                <span className="flex items-center justify-between font-medium">
                  مستوى الصوت
                  <span className="tabular-nums text-muted-foreground">{Math.round(preferences.volume * 100)}%</span>
                </span>
                <input
                  type="range"
                  min="0"
                  max="1"
                  step="0.05"
                  value={preferences.volume}
                  onChange={(event) => change("volume", Number(event.target.value))}
                  disabled={!preferences.enabled || !preferences.soundEnabled}
                  className="w-full accent-primary"
                />
              </label>
            </div>
            <Button
              variant="outline"
              onClick={() => void playNotificationSound(preferences.sound, preferences.volume)}
              disabled={!preferences.enabled || !preferences.soundEnabled}
            >
              <Volume2 className="size-4" /> تجربة الصوت
            </Button>
          </div>
        )}
      </SectionCard>

      <SectionCard title="التحكم في أنواع الإشعارات" withHeaderBorder>
        <div className="space-y-3">
          {categories.map((category) => (
            <div key={category.key} className="flex items-center justify-between gap-4 rounded-xl border p-4">
              <div className="min-w-0">
                <p className="font-medium">{category.label}</p>
                <p className="mt-1 text-sm text-muted-foreground">{category.description}</p>
              </div>
              <Toggle
                checked={Boolean(preferences[category.key])}
                onChange={(value) => change(category.key, value)}
                disabled={!preferences.enabled}
              />
            </div>
          ))}
        </div>
      </SectionCard>

      <div className="flex justify-end">
        <Button onClick={() => mutation.mutate(preferences)} disabled={mutation.isPending || query.isLoading}>
          {mutation.isPending ? <Loader2 className="size-4 animate-spin" /> : <Save className="size-4" />}
          حفظ إعدادات الإشعارات
        </Button>
      </div>
      <p className="text-xs text-muted-foreground">
        <BellRing className="mr-1 inline size-3" />
        الإعدادات محفوظة في SQLite على هذا الجهاز وتعمل دون خدمات إنترنت خارجية.
      </p>
    </div>
  );
}
