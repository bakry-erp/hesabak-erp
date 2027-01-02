import { describe, expect, it } from "vitest";

import { defaultSettings, mergeRawSettings, normalizeSettings, serializeSettings } from "./useSettings";

describe("shop name persistence", () => {
  it("keeps the last custom name when a database read temporarily returns a default", () => {
    const merged = mergeRawSettings(
      { shop_name: defaultSettings.shopName, ui_theme: "light" },
      { shop_name: "معرض البكري", shop_address: "الجيزة" },
    );

    expect(merged.shop_name).toBe("معرض البكري");
    expect(merged.shop_address).toBe("الجيزة");
  });

  it("prefers a non-default name returned by SQLite over an older cache", () => {
    const merged = mergeRawSettings(
      { shop_name: "معرض البكري - فرع الجيزة" },
      { shop_name: "معرض البكري" },
    );

    expect(merged.shop_name).toBe("معرض البكري - فرع الجيزة");
  });

  it("serializes the business name to the exact SQLite setting key", () => {
    const raw = serializeSettings({ ...defaultSettings, shopName: "معرض البكري" });
    expect(raw.shop_name).toBe("معرض البكري");
    expect(normalizeSettings(raw).shopName).toBe("معرض البكري");
  });

  it("preserves the cached business name when SQLite omits the key", () => {
    expect(mergeRawSettings({ ui_theme: "dark" }, { shop_name: "معرض البكري" }).shop_name)
      .toBe("معرض البكري");
  });

  it("preserves the cached business name when SQLite returns an empty value", () => {
    expect(mergeRawSettings({ shop_name: "   " }, { shop_name: "معرض البكري" }).shop_name)
      .toBe("معرض البكري");
  });

  it("keeps the product name out of the business name fallback path", () => {
    const merged = mergeRawSettings(
      { shop_name: "حسابك ERP" },
      { shop_name: "معرض البكري" },
    );
    expect(merged.shop_name).toBe("حسابك ERP");
  });
});
