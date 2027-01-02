import { useEffect } from "react";
import { create } from "zustand";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { toast } from "sonner";

import { parseAppError } from "@/modules/items/utils";
import { invoke } from "@/shared/utils/invoke";

type RawSettings = Record<string, string>;

export type ReceiptSize = "full" | "mini";
export type UITheme = "light" | "dark" | "bluegold";

export type SettingsValues = {
  theme: UITheme;
  shopName: string;
  shopAddress: string;
  shopPhone: string;
  shopLogoPath: string;
  shopIconName: string;
  currencySymbol: string;
  taxPercent: number;
  receiptSize: ReceiptSize;
  invoicePrefix: string;
  purchasePrefix: string;
  returnPrefix: string;
  defaultPrinter: string;
  lowStockAlert: boolean;
  backupIntervalHours: number;
  showShopNameOnReceipt: boolean;
  showShopAddressOnReceipt: boolean;
  showShopPhoneOnReceipt: boolean;
  showThankYouOnReceipt: boolean;
  receiptThankYouMessage: string;
};

export const defaultSettings: SettingsValues = {
  theme: "light",
  shopName: "اسم المحل",
  shopAddress: "العنوان",
  shopPhone: "",
  shopLogoPath: "",
  shopIconName: "store",
  currencySymbol: "ج.م",
  taxPercent: 0,
  receiptSize: "full",
  invoicePrefix: "INV",
  purchasePrefix: "PUR",
  returnPrefix: "RET",
  defaultPrinter: "",
  lowStockAlert: true,
  backupIntervalHours: 4,
  showShopNameOnReceipt: true,
  showShopAddressOnReceipt: true,
  showShopPhoneOnReceipt: true,
  showThankYouOnReceipt: true,
  receiptThankYouMessage: "شكراً لزيارتكم",
};

const SETTINGS_CACHE_KEY = "hesabak.settings.cache.v1";
const THEME_CACHE_KEY = "hesabak.ui.theme";

function readCachedRawSettings(): RawSettings {
  try {
    const value = localStorage.getItem(SETTINGS_CACHE_KEY);
    if (!value) return {};
    const parsed: unknown = JSON.parse(value);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    return Object.fromEntries(
      Object.entries(parsed).filter((entry): entry is [string, string] => typeof entry[1] === "string"),
    );
  } catch {
    return {};
  }
}

export function mergeRawSettings(
  raw: Partial<RawSettings> | null | undefined,
  cached: Partial<RawSettings> | null | undefined,
): RawSettings {
  const merged: RawSettings = {};
  for (const source of [cached, raw]) {
    for (const [key, value] of Object.entries(source ?? {})) {
      if (typeof value === "string") merged[key] = value;
    }
  }
  const storedName = cached?.shop_name?.trim();
  const databaseName = raw?.shop_name?.trim();
  const isDefaultName = (value: string | undefined) =>
    !value || value === defaultSettings.shopName;
  // A transient/legacy default value returned by a stale read must not replace
  // a non-default business name that was already saved on this device.
  if (isDefaultName(databaseName) && !isDefaultName(storedName)) {
    merged.shop_name = storedName!;
  }
  return merged;
}

function cacheRawSettings(raw: RawSettings): void {
  try {
    localStorage.setItem(SETTINGS_CACHE_KEY, JSON.stringify(raw));
    if (raw.ui_theme === "light" || raw.ui_theme === "dark" || raw.ui_theme === "bluegold") {
      localStorage.setItem(THEME_CACHE_KEY, raw.ui_theme);
    }
  } catch {
    // SQLite remains the source of truth when browser storage is unavailable.
  }
}

export function normalizeSettings(
  raw: Partial<RawSettings> | null | undefined,
): SettingsValues {
  return {
    theme: raw?.ui_theme === "dark" || raw?.ui_theme === "bluegold" ? raw.ui_theme : "light",
    shopName: readText(raw?.shop_name, defaultSettings.shopName),
    shopAddress: readText(raw?.shop_address, defaultSettings.shopAddress),
    shopPhone: readText(raw?.shop_phone, defaultSettings.shopPhone),
    shopLogoPath: readText(raw?.shop_logo_path, defaultSettings.shopLogoPath),
    shopIconName: readText(raw?.shop_icon_name, defaultSettings.shopIconName),
    currencySymbol: readText(raw?.currency_symbol, defaultSettings.currencySymbol),
    taxPercent: readNumber(raw?.tax_percent, defaultSettings.taxPercent),
    receiptSize: raw?.receipt_size === "mini" ? "mini" : "full",
    invoicePrefix: readText(raw?.invoice_prefix, defaultSettings.invoicePrefix),
    purchasePrefix: readText(raw?.purchase_prefix, defaultSettings.purchasePrefix),
    returnPrefix: readText(raw?.return_prefix, defaultSettings.returnPrefix),
    defaultPrinter: readText(raw?.default_printer, defaultSettings.defaultPrinter),
    lowStockAlert: readBoolean(raw?.low_stock_alert, defaultSettings.lowStockAlert),
    backupIntervalHours: readNumber(raw?.backup_interval_hours, defaultSettings.backupIntervalHours),
    showShopNameOnReceipt: readBoolean(raw?.show_shop_name_on_receipt, defaultSettings.showShopNameOnReceipt),
    showShopAddressOnReceipt: readBoolean(raw?.show_shop_address_on_receipt, defaultSettings.showShopAddressOnReceipt),
    showShopPhoneOnReceipt: readBoolean(raw?.show_shop_phone_on_receipt, defaultSettings.showShopPhoneOnReceipt),
    showThankYouOnReceipt: readBoolean(raw?.show_thank_you_on_receipt, defaultSettings.showThankYouOnReceipt),
    receiptThankYouMessage: readText(raw?.receipt_thank_you_message, defaultSettings.receiptThankYouMessage),
  };
}

export function serializeSettings(settings: SettingsValues): RawSettings {
  return {
    ui_theme: settings.theme,
    shop_name: settings.shopName.trim(),
    shop_address: settings.shopAddress.trim(),
    shop_phone: settings.shopPhone.trim(),
    shop_logo_path: settings.shopLogoPath.trim(),
    shop_icon_name: settings.shopIconName.trim(),
    currency_symbol: settings.currencySymbol.trim(),
    tax_percent: String(settings.taxPercent),
    receipt_size: settings.receiptSize,
    invoice_prefix: settings.invoicePrefix.trim(),
    purchase_prefix: settings.purchasePrefix.trim(),
    return_prefix: settings.returnPrefix.trim(),
    default_printer: settings.defaultPrinter.trim(),
    low_stock_alert: settings.lowStockAlert ? "1" : "0",
    backup_interval_hours: String(settings.backupIntervalHours),
    show_shop_name_on_receipt: settings.showShopNameOnReceipt ? "1" : "0",
    show_shop_address_on_receipt: settings.showShopAddressOnReceipt ? "1" : "0",
    show_shop_phone_on_receipt: settings.showShopPhoneOnReceipt ? "1" : "0",
    show_thank_you_on_receipt: settings.showThankYouOnReceipt ? "1" : "0",
    receipt_thank_you_message: settings.receiptThankYouMessage.trim(),
  };
}

type SettingsStore = {
  settings: SettingsValues;
  isReady: boolean;
  setSettings: (next: SettingsValues | ((current: SettingsValues) => SettingsValues)) => void;
};

const settingsStore = create<SettingsStore>((set) => ({
  settings: normalizeSettings(readCachedRawSettings()),
  isReady: false,
  setSettings: (next) => set((state) => ({
    settings: typeof next === "function" ? next(state.settings) : next,
  })),
}));

/** One shared settings state for the sidebar, settings page and all feature modules. */
export async function loadSettingsFromDatabase(): Promise<SettingsValues> {
  const raw = await invoke<RawSettings>("get_settings", undefined, { toast: false });
  const merged = mergeRawSettings(raw, readCachedRawSettings());
  cacheRawSettings(merged);
  const normalized = normalizeSettings(merged);
  settingsStore.setState({ settings: normalized, isReady: true });
  return normalized;
}

export function useSettings() {
  const queryClient = useQueryClient();
  const settings = settingsStore((state) => state.settings);
  const isReady = settingsStore((state) => state.isReady);
  const setSettings = settingsStore((state) => state.setSettings);

  const settingsQuery = useQuery({
    queryKey: ["settings"],
    staleTime: Infinity,
    gcTime: Infinity,
    queryFn: loadSettingsFromDatabase,
  });

  useEffect(() => {
    if (settingsQuery.isError) {
      settingsStore.setState({ isReady: true });
      toast.error(parseAppError(settingsQuery.error).message_ar);
    }
  }, [settingsQuery.isError, settingsQuery.error]);

  const saveSettings = useMutation({
    mutationFn: async (next: SettingsValues) => {
      const raw = serializeSettings(next);
      await invoke<boolean>("update_settings", { updates: raw }, { toast: false });
      const persisted = await invoke<RawSettings>("get_settings", undefined, { toast: false });
      if (persisted.shop_name?.trim() !== raw.shop_name) {
        throw new Error("تم إرسال اسم المنشأة للحفظ، لكن التحقق من قاعدة البيانات أعاد قيمة مختلفة. لم يتم تأكيد الحفظ.");
      }
      return { next, raw };
    },
    onSuccess: async ({ next, raw }) => {
      cacheRawSettings(raw);
      settingsStore.setState({ settings: next, isReady: true });
      queryClient.setQueryData(["settings"], next);
      toast.success("تم حفظ الإعدادات بنجاح");
    },
    onError: (error) => toast.error(parseAppError(error).message_ar),
  });

  return {
    settings,
    setSettings,
    isLoading: settingsQuery.isLoading,
    isReady,
    isSaving: saveSettings.isPending,
    saveSettings: saveSettings.mutateAsync,
  };
}

function readText(value: string | undefined, fallback: string): string {
  const trimmed = value?.trim();
  return trimmed ? trimmed : fallback;
}

function readNumber(value: string | undefined, fallback: number): number {
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : fallback;
}

function readBoolean(value: string | undefined, fallback: boolean): boolean {
  if (value === undefined) return fallback;
  return value === "1" || value === "true" || value === "yes";
}
