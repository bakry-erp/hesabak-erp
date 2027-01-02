import { invoke } from "@/shared/utils/invoke";

export type LocalNotification = {
  id: number;
  notificationType: string;
  title: string;
  body: string;
  entityType: string | null;
  entityId: string | null;
  severity: "info" | "warning" | "critical";
  isRead: number;
  createdAt: string;
  readAt: string | null;
};

export type NotificationPreferences = {
  enabled: boolean;
  soundEnabled: boolean;
  sound: "bell" | "soft" | "urgent" | "cash" | "success";
  volume: number;
  lowStockEnabled: boolean;
  salesEnabled: boolean;
  purchasesEnabled: boolean;
  financeEnabled: boolean;
  sessionEventsEnabled: boolean;
  systemEnabled: boolean;
};

export const defaultNotificationPreferences: NotificationPreferences = {
  enabled: true,
  soundEnabled: true,
  sound: "bell",
  volume: 0.65,
  lowStockEnabled: true,
  salesEnabled: true,
  purchasesEnabled: true,
  financeEnabled: true,
  sessionEventsEnabled: true,
  systemEnabled: true,
};

export const notificationKeys = {
  list: ["notifications", "local"] as const,
  unread: ["notifications", "unread-count"] as const,
  preferences: ["notifications", "preferences"] as const,
};

export const listNotifications = () =>
  invoke<LocalNotification[]>("list_notifications", undefined, { toast: false });

export const getUnreadNotificationCount = () =>
  invoke<number>("get_unread_notification_count", undefined, { toast: false });

export const getNotificationPreferences = async () => {
  const value = await invoke<NotificationPreferences>("get_notification_preferences", undefined, { toast: false });
  return { ...defaultNotificationPreferences, ...value };
};

export const saveNotificationPreferences = (preferences: NotificationPreferences) =>
  invoke<NotificationPreferences>("update_notification_preferences", { preferences }, { toast: false });

export const markNotificationRead = (notificationId: number) =>
  invoke<boolean>("mark_notification_read", { notificationId }, { toast: false });

export const markAllNotificationsRead = () =>
  invoke<number>("mark_all_notifications_read", undefined, { toast: false });

export const deleteNotification = (notificationId: number) =>
  invoke<boolean>("delete_notification", { notificationId }, { toast: false });
