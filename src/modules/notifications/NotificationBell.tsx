import { useEffect, useRef } from "react";
import { useNavigate } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import { Bell } from "lucide-react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import {
  getNotificationPreferences,
  getUnreadNotificationCount,
  listNotifications,
  notificationKeys,
} from "@/modules/notifications/api";
import { playNotificationSound } from "@/modules/notifications/sound";

function allowsSound(type: string, preferences: Awaited<ReturnType<typeof getNotificationPreferences>>) {
  if (!preferences.enabled) return false;
  if (type === "low_stock") return preferences.lowStockEnabled;
  if (type.startsWith("shift_")) return preferences.sessionEventsEnabled;
  if (type === "sale") return preferences.salesEnabled;
  if (type === "purchase") return preferences.purchasesEnabled;
  if (type === "expense" || type === "finance") return preferences.financeEnabled;
  return preferences.systemEnabled;
}

export function NotificationBell() {
  const navigate = useNavigate();
  const previousIds = useRef<Set<number> | null>(null);

  const listQuery = useQuery({
    queryKey: notificationKeys.list,
    queryFn: listNotifications,
    refetchInterval: 30_000,
  });
  const countQuery = useQuery({
    queryKey: notificationKeys.unread,
    queryFn: getUnreadNotificationCount,
    refetchInterval: 30_000,
  });
  const preferencesQuery = useQuery({
    queryKey: notificationKeys.preferences,
    queryFn: getNotificationPreferences,
    staleTime: 60_000,
  });

  useEffect(() => {
    const items = listQuery.data;
    const preferences = preferencesQuery.data;
    if (!items) return;
    const unread = items.filter((item) => item.isRead === 0);
    const currentIds = new Set(unread.map((item) => item.id));
    const previous = previousIds.current;

    if (previous && preferences?.enabled) {
      const newItems = unread.filter((item) =>
        !previous.has(item.id) && allowsSound(item.notificationType, preferences),
      );
      if (newItems.length > 0) {
        const newest = newItems[0];
        if (preferences.soundEnabled) {
          void playNotificationSound(preferences.sound, preferences.volume);
        }
        toast(newest.title, { description: newest.body, duration: 6500 });
      }
    }
    previousIds.current = currentIds;
  }, [listQuery.data, preferencesQuery.data]);

  const unreadCount = countQuery.data ?? 0;

  return (
    <Button
      type="button"
      variant="outline"
      size="icon"
      className="relative"
      aria-label={unreadCount > 0 ? `الإشعارات، ${unreadCount} غير مقروءة` : "الإشعارات"}
      onClick={() => navigate("/notifications")}
    >
      <Bell className="size-4" />
      {unreadCount > 0 ? (
        <Badge className="absolute -right-2 -top-2 flex h-5 min-w-5 items-center justify-center rounded-full px-1 text-[10px]">
          {unreadCount > 99 ? "99+" : unreadCount}
        </Badge>
      ) : null}
    </Button>
  );
}
