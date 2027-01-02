import { createBrowserRouter } from "react-router-dom";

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
