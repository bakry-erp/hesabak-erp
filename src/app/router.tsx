import { createBrowserRouter } from "react-router-dom";
import type { QueryClient } from "@tanstack/react-query";
import { invoke } from "@/shared/utils/invoke";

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
export function preloadAppData(queryClient: QueryClient): Promise<unknown[]> {
  const cacheOptions = { staleTime: Infinity };
  return Promise.allSettled([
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
      queryFn: () => invoke("search_items", { query: null, categoryId: null }, { toast: false }),
      ...cacheOptions,
    }),
    queryClient.prefetchQuery({
      queryKey: ["customers", ""],
      queryFn: () => invoke("list_customers", { search: null }, { toast: false }),
      ...cacheOptions,
    }),
    queryClient.prefetchQuery({
      queryKey: ["suppliers"],
      queryFn: () => invoke("list_suppliers", { search: null }, { toast: false }),
      ...cacheOptions,
    }),
    queryClient.prefetchQuery({
      queryKey: ["invoice-stats"],
      queryFn: () => invoke("get_invoice_stats", undefined, { toast: false }),
      ...cacheOptions,
    }),
  ]);
}
