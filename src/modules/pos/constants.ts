// Keep the POS catalog in the session cache; successful sale/stock mutations
// invalidate these keys so reopening the page never reloads unchanged data.
export const POS_STALE_TIME_MS = Number.POSITIVE_INFINITY;

export const posKeys = {
  categories: ["categories"] as const,
  items: (query: string, categoryId: number | null) =>
    ["pos-items", query, categoryId] as const,
  customers: (query: string) => ["customers", query] as const,
};
