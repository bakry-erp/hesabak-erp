import { createBrowserRouter } from "react-router-dom";
import type { QueryClient } from "@tanstack/react-query";
import { invoke } from "@/shared/utils/invoke";
import { today, lastDays } from "@/modules/dashboard/utils";
import { PAGE_SIZE, salesKeys } from "@/modules/sales/constants";
import { buildFilters as buildSalesFilters } from "@/modules/sales/utils";
import { PURCHASES_PAGE_SIZE } from "@/modules/purchases/constants";
import { mergeRawSettings, normalizeSettings } from "@/modules/settings/useSettings";

import { AppLayout } from "@/app/layout";
import { LazyRoute } from "@/app/routing/LazyRoute";
import {
  FeatureRoute,
  ProtectedPosRoute,
  RequireAuth,
} from "@/app/routing/guards";

export const router = createBrowserRouter([
  {
    path: "/",
    element: (
      <RequireAuth>
        <AppLayout />
      </RequireAuth>
    ),
    children: [
      {
        index: true,
        element: <LazyRoute loader={() => import("@/modules/dashboard")} />,
      },
      {
        path: "pos",
        element: <ProtectedPosRoute />,
      },
      {
        path: "items",
        element: <LazyRoute loader={() => import("@/modules/items")} />,
      },
      {
        path: "sales",
        element: <LazyRoute loader={() => import("@/modules/sales")} />,
      },
      {
        path: "purchases",
        element: (
          <FeatureRoute feature="purchases">
            <LazyRoute loader={() => import("@/modules/purchases")} />
          </FeatureRoute>
        ),
      },
      {
        path: "customers",
        element: <LazyRoute loader={() => import("@/modules/customers")} />,
      },
      {
        path: "suppliers",
        element: <LazyRoute loader={() => import("@/modules/suppliers")} />,
      },
      {
        path: "finance",
        element: (
          <FeatureRoute feature="finance">
            <LazyRoute loader={() => import("@/modules/finance")} />
          </FeatureRoute>
        ),
      },
      {
        path: "reports",
        element: (
          <FeatureRoute feature="reports">
            <LazyRoute loader={() => import("@/modules/reports")} />
          </FeatureRoute>
        ),
      },
      {
        path: "settings",
        element: (
          <FeatureRoute feature="settings">
            <LazyRoute loader={() => import("@/modules/settings")} />
          </FeatureRoute>
        ),
      },
      { path: "accounting", element: (
        <FeatureRoute feature="accounting">
          <LazyRoute loader={() => import("@/modules/accounting")} />
        </FeatureRoute>
      ) },
      { path: "branches", element: (
        <FeatureRoute feature="branches">
          <LazyRoute loader={() => import("@/modules/branches")} />
        </FeatureRoute>
      ) },
      { path: "assets", element: (
        <FeatureRoute feature="assets">
          <LazyRoute loader={() => import("@/modules/assets")} />
        </FeatureRoute>
      ) },
      { path: "hr", element: (
        <FeatureRoute feature="hr">
          <LazyRoute loader={() => import("@/modules/hr")} />
        </FeatureRoute>
      ) },
      { path: "payroll", element: (
        <FeatureRoute feature="payroll">
          <LazyRoute loader={() => import("@/modules/payroll")} />
        </FeatureRoute>
      ) },
      { path: "tax", element: (
        <FeatureRoute feature="tax">
          <LazyRoute loader={() => import("@/modules/tax")} />
        </FeatureRoute>
      ) },
      { path: "audit", element: (
        <FeatureRoute feature="audit">
          <LazyRoute loader={() => import("@/modules/audit")} />
        </FeatureRoute>
      ) },
      { path: "notifications", element: (
        <FeatureRoute feature="notifications">
          <LazyRoute loader={() => import("@/modules/notifications")} />
        </FeatureRoute>
      ) },
      { path: "warehouses", element: (
        <FeatureRoute feature="warehouses">
          <LazyRoute loader={() => import("@/modules/warehouses")} />
        </FeatureRoute>
      ) },
    ],
  },
]);


/** Preload route bundles after the authenticated shell is ready. */
export function preloadAppRoutes(): Promise<unknown[]> {
  return Promise.allSettled([
    import("@/modules/dashboard"), import("@/modules/items"), import("@/modules/sales"),
    import("@/modules/customers"), import("@/modules/suppliers"), import("@/modules/purchases"),
    import("@/modules/finance"), import("@/modules/reports"), import("@/modules/settings"),
    import("@/modules/accounting"), import("@/modules/branches"), import("@/modules/assets"),
    import("@/modules/hr"), import("@/modules/payroll"), import("@/modules/tax"),
    import("@/modules/audit"), import("@/modules/notifications"), import("@/modules/warehouses"),
  ]);
}


/**
 * Warm shared datasets used by the busiest pages after login. The keys match
 * the corresponding page hooks so their first render can reuse these results.
 */
export function preloadAppData(
  queryClient: QueryClient,
  canViewFinancials: boolean,
): Promise<unknown[]> {
  const cacheOptions = { staleTime: Infinity };
  const todayValue = today();
  const days = lastDays(7);
  const dateFrom = days[0]?.iso ?? todayValue;
  const dateTo = days[days.length - 1]?.iso ?? todayValue;
  const now = new Date();
  const monthStart = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-01`;

  const tasks: Array<Promise<unknown>> = [
    queryClient.prefetchQuery({
      queryKey: ["settings"],
      queryFn: async () => {
        const raw = await invoke<Record<string, string>>("get_settings", undefined, { toast: false });
        let cached: Record<string, string> = {};
        try {
          const stored = localStorage.getItem("hesabak.settings.cache.v1");
          if (stored) {
            const parsed: unknown = JSON.parse(stored);
            if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
              cached = Object.fromEntries(
                Object.entries(parsed).filter((entry): entry is [string, string] => typeof entry[1] === "string"),
              );
            }
          }
        } catch {
          // Local cache is optional; SQLite remains authoritative.
        }
        return normalizeSettings(mergeRawSettings(raw, cached));
      },
      ...cacheOptions,
    }),
    // Core inventory data shared by Items, POS, Purchases and quick-add flows.
    queryClient.prefetchQuery({
      queryKey: ["categories"],
      queryFn: () => invoke("list_categories", undefined, { toast: false }),
      ...cacheOptions,
    }),
    queryClient.prefetchQuery({
      queryKey: ["items-stats"],
      queryFn: () => invoke("list_items", {
        search: null, categoryId: null, limit: null, offset: null,
      }, { toast: false }),
      ...cacheOptions,
    }),
    queryClient.prefetchQuery({
      queryKey: ["items", "", null],
      queryFn: () => invoke("list_items", {
        search: null, categoryId: null, limit: null, offset: null,
      }, { toast: false }),
      ...cacheOptions,
    }),
    queryClient.prefetchQuery({
      queryKey: ["pos-items", "", null],
      queryFn: () => invoke("search_items", {
        query: null, categoryId: null,
      }, { toast: false }),
      ...cacheOptions,
    }),

    // PartyPage uses singular keys; Finance/POS pickers use plural keys.
    queryClient.prefetchQuery({
      queryKey: ["customer", ""],
      queryFn: () => invoke("list_customers", { search: null }, { toast: false }),
      ...cacheOptions,
    }),
    queryClient.prefetchQuery({
      queryKey: ["supplier", ""],
      queryFn: () => invoke("list_suppliers", { search: null }, { toast: false }),
      ...cacheOptions,
    }),
    queryClient.prefetchQuery({
      queryKey: ["customers"],
      queryFn: () => invoke("list_customers", undefined, { toast: false }),
      ...cacheOptions,
    }),
    queryClient.prefetchQuery({
      queryKey: ["suppliers"],
      queryFn: () => invoke("list_suppliers", undefined, { toast: false }),
      ...cacheOptions,
    }),

    // First screen of Sales and Purchases.
    queryClient.prefetchQuery({
      queryKey: salesKeys.stats,
      queryFn: () => invoke("get_invoice_stats", undefined, { toast: false }),
      ...cacheOptions,
    }),
    queryClient.prefetchQuery({
      queryKey: salesKeys.list("", "", "", "", "", "", PAGE_SIZE),
      queryFn: () => invoke("list_invoices", {
        filters: buildSalesFilters({
          dateFrom: "",
          dateTo: "",
          customerSearch: "",
          invoiceSearch: "",
          status: "",
          paymentMethod: "",
          limit: PAGE_SIZE,
          offset: 0,
        }),
      }, { toast: false }),
      ...cacheOptions,
    }),
    queryClient.prefetchQuery({
      queryKey: ["purchases-stats"],
      queryFn: () => invoke("get_purchase_stats", undefined, { toast: false }),
      ...cacheOptions,
    }),
    queryClient.prefetchQuery({
      queryKey: ["purchases", "", "", "", "", PURCHASES_PAGE_SIZE],
      queryFn: () => invoke("list_purchases", {
        filters: {
          dateFrom: null,
          dateTo: null,
          supplierId: null,
          status: null,
          limit: PURCHASES_PAGE_SIZE,
          offset: 0,
        },
      }, { toast: false }),
      ...cacheOptions,
    }),

    // Finance starts on the receipts tab.
    queryClient.prefetchQuery({
      queryKey: ["payments", "in", "customer"],
      queryFn: () => invoke("list_payments", {
        direction: "in",
        entityType: "customer",
      }, { toast: false }),
      ...cacheOptions,
    }),
    queryClient.prefetchQuery({
      queryKey: ["expense-categories"],
      queryFn: () => invoke("list_expense_categories", undefined, { toast: false }),
      ...cacheOptions,
    }),

    // Complete dashboard payload, so the first visit does not refetch each panel.
    queryClient.prefetchQuery({
      queryKey: ["dashboard", todayValue, dateFrom, dateTo],
      queryFn: async () => {
        const invoiceFilters = {
          dateFrom: null,
          dateTo: null,
          customerSearch: null,
          status: null,
          paymentMethod: null,
          limit: 5,
          offset: 0,
        };
        const [dailySales, topItems, salesByPeriod, lowStock, recentInvoices] =
          await Promise.all([
            invoke("report_daily_sales", { date: todayValue }, { toast: false }),
            invoke("report_top_items", { dateFrom, dateTo, limit: 5 }, { toast: false }),
            invoke("report_sales_by_period", { dateFrom, dateTo, groupBy: "day" }, { toast: false }),
            invoke("report_low_stock", { threshold: null }, { toast: false }),
            invoke("list_invoices", { filters: invoiceFilters }, { toast: false }),
          ]);
        return { dailySales, topItems, salesByPeriod, lowStock, recentInvoices };
      },
      ...cacheOptions,
    }),
  ];

  if (canViewFinancials) {
    tasks.push(queryClient.prefetchQuery({
      queryKey: ["dashboard-financial-overview", monthStart, todayValue],
      queryFn: () => invoke("report_financial_overview", {
        dateFrom: monthStart,
        dateTo: todayValue,
      }, { toast: false }),
      ...cacheOptions,
    }));
  }

  return Promise.allSettled(tasks);
}
