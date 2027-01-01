import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Bell, CheckCheck, CircleAlert, Trash2 } from "lucide-react";
import { toast } from "sonner";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { SectionCard } from "@/shared/components/SectionCard";
import {
  deleteNotification,
  getUnreadNotificationCount,
  listNotifications,
  markAllNotificationsRead,
  markNotificationRead,
  notificationKeys,
} from "@/modules/notifications/api";

const dateFormatter = new Intl.DateTimeFormat("ar-EG", {
  dateStyle: "medium",
  timeStyle: "short",
});

function severityLabel(value: string) {
  if (value === "critical") return "حرج";
  if (value === "warning") return "تحذير";
  return "معلومة";
}

function notificationTypeLabel(value: string) {
  const labels: Record<string, string> = {
    low_stock: "المخزون",
    shift_opened: "الورديات",
    shift_closed: "الورديات",
    sale: "المبيعات",
    purchase: "المشتريات",
    expense: "المالية",
    finance: "المالية",
    system: "النظام",
  };
  return labels[value] ?? "عام";
}

export default function NotificationsPage() {
  const queryClient = useQueryClient();
  const listQuery = useQuery({
    queryKey: notificationKeys.list,
    queryFn: listNotifications,
    refetchInterval: 30_000,
  });
  const unreadQuery = useQuery({
    queryKey: notificationKeys.unread,
    queryFn: getUnreadNotificationCount,
    refetchInterval: 30_000,
  });

  const refresh = async () => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: notificationKeys.list }),
      queryClient.invalidateQueries({ queryKey: notificationKeys.unread }),
    ]);
  };

  const markReadMutation = useMutation({
    mutationFn: markNotificationRead,
    onSuccess: refresh,
    onError: () => toast.error("تعذر تحديث حالة الإشعار"),
  });
  const markAllMutation = useMutation({
    mutationFn: markAllNotificationsRead,
    onSuccess: refresh,
    onError: () => toast.error("تعذر تعليم الإشعارات كمقروءة"),
  });
  const deleteMutation = useMutation({
    mutationFn: deleteNotification,
    onSuccess: refresh,
    onError: () => toast.error("تعذر حذف الإشعار"),
  });

  const notifications = listQuery.data ?? [];
  const unreadCount = unreadQuery.data ?? 0;

  return (
    <div className="space-y-6 p-6" dir="rtl">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <p className="text-xs font-semibold text-muted-foreground">مركز التنبيهات المحلي</p>
          <h1 className="mt-2 text-3xl font-semibold tracking-tight">الإشعارات والتنبيهات</h1>
          <p className="mt-2 text-sm text-muted-foreground">
            تُحفظ الإشعارات في قاعدة SQLite المحلية، ولا تحتاج إلى إنترنت أو خدمة Push خارجية.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Badge variant={unreadCount > 0 ? "default" : "secondary"}>{unreadCount} غير مقروء</Badge>
          <Button
            variant="outline"
            onClick={() => markAllMutation.mutate()}
            disabled={unreadCount === 0 || markAllMutation.isPending}
          >
            <CheckCheck className="size-4" /> تعليم الكل كمقروء
          </Button>
        </div>
      </header>

      <SectionCard title="سجل الإشعارات" withHeaderBorder>
        {listQuery.isLoading ? (
          <p className="py-10 text-center text-sm text-muted-foreground">جاري تحميل الإشعارات المحلية...</p>
        ) : notifications.length === 0 ? (
          <div className="py-12 text-center">
            <Bell className="mx-auto size-10 text-muted-foreground/60" />
            <p className="mt-3 font-medium">لا توجد إشعارات حاليًا</p>
            <p className="mt-1 text-sm text-muted-foreground">ستظهر هنا تنبيهات المخزون والورديات والأحداث التشغيلية.</p>
          </div>
        ) : (
          <div className="space-y-3">
            {notifications.map((item) => (
              <article key={item.id} className={`rounded-xl border p-4 ${item.isRead === 0 ? "bg-primary/[0.035]" : "bg-card"}`}>
                <div className="flex flex-wrap items-start justify-between gap-3">
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <h2 className="font-semibold">{item.title}</h2>
                      {item.isRead === 0 ? <Badge>جديد</Badge> : <Badge variant="secondary">مقروء</Badge>}
                      <Badge variant={item.severity === "critical" ? "destructive" : "outline"}>
                        {severityLabel(item.severity)}
                      </Badge>
                      <Badge variant="secondary">{notificationTypeLabel(item.notificationType)}</Badge>
                    </div>
                    <p className="mt-2 whitespace-pre-wrap text-sm leading-7 text-muted-foreground">{item.body}</p>
                    <p className="mt-2 text-xs text-muted-foreground">
                      {dateFormatter.format(new Date(item.createdAt))}
                    </p>
                  </div>
                  <div className="flex shrink-0 items-center gap-2">
                    {item.isRead === 0 ? (
                      <Button size="sm" variant="outline" onClick={() => markReadMutation.mutate(item.id)}>
                        <CheckCheck className="size-4" /> مقروء
                      </Button>
                    ) : null}
                    <Button size="icon" variant="ghost" aria-label="حذف الإشعار" onClick={() => deleteMutation.mutate(item.id)}>
                      <Trash2 className="size-4" />
                    </Button>
                  </div>
                </div>
              </article>
            ))}
          </div>
        )}
      </SectionCard>
      <p className="text-xs text-muted-foreground">
        <CircleAlert className="mr-1 inline size-3" />
        إعدادات تشغيل الإشعارات والصوت وأنواع التنبيهات موجودة داخل الإعدادات.
      </p>
    </div>
  );
}
