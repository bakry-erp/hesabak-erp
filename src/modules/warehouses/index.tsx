import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo, useState } from "react";

import { SectionCard } from "@/shared/components/SectionCard";
import { invoke } from "@/shared/utils/invoke";

type Warehouse = {
  id: number;
  code: string;
  name_ar: string;
  address: string | null;
  phone: string | null;
  is_main: number;
  is_active: number;
  created_at: string;
};

type StockRow = {
  warehouse_id: number;
  warehouse_name: string;
  item_id: number;
  item_name_ar: string;
  barcode: string | null;
  quantity: number;
  total_stock: number;
  min_stock: number;
};

type Transfer = {
  id: number;
  transfer_no: string;
  from_warehouse_id: number;
  from_warehouse_name: string;
  to_warehouse_id: number;
  to_warehouse_name: string;
  status: string;
  notes: string | null;
  created_at: string;
  item_count: number;
  total_units: number;
};

const field =
  "min-h-11 w-full rounded-lg border border-input bg-background px-3 py-2 text-sm outline-none focus:border-primary focus:ring-2 focus:ring-primary/15";
const action =
  "rounded-lg bg-primary px-4 py-2.5 text-sm font-semibold text-primary-foreground disabled:cursor-not-allowed disabled:opacity-50";

export default function WarehousesPage() {
  const client = useQueryClient();
  const [newWarehouse, setNewWarehouse] = useState({ code: "", nameAr: "", address: "" });
  const [search, setSearch] = useState("");
  const [filterWarehouseId, setFilterWarehouseId] = useState("");
  const [transfer, setTransfer] = useState({
    fromWarehouseId: "",
    toWarehouseId: "",
    itemId: "",
    quantity: "1",
    notes: "",
  });

  const warehousesQuery = useQuery({
    queryKey: ["warehouses"],
    queryFn: () => invoke<Warehouse[]>("list_warehouses"),
  });
  const warehouseId = filterWarehouseId ? Number(filterWarehouseId) : null;
  const stockQuery = useQuery({
    queryKey: ["warehouse-stock", warehouseId, search],
    queryFn: () =>
      invoke<StockRow[]>("list_warehouse_stock", {
        warehouseId,
        search: search.trim() || null,
      }),
  });
  const transfersQuery = useQuery({
    queryKey: ["stock-transfers"],
    queryFn: () => invoke<Transfer[]>("list_stock_transfers"),
  });

  const transferStockQuery = useQuery({
    queryKey: ["warehouse-transfer-stock", transfer.fromWarehouseId],
    enabled: Boolean(transfer.fromWarehouseId),
    queryFn: () =>
      invoke<StockRow[]>("list_warehouse_stock", {
        warehouseId: Number(transfer.fromWarehouseId),
        search: null,
      }),
  });

  const warehouses = warehousesQuery.data ?? [];
  const stock = stockQuery.data ?? [];
  const transferStock = transferStockQuery.data ?? [];
  const transfers = transfersQuery.data ?? [];
  const selectedStockItem = useMemo(
    () => transferStock.find((row) => row.item_id === Number(transfer.itemId)),
    [transferStock, transfer.itemId],
  );

  const invalidate = async () => {
    await Promise.all([
      client.invalidateQueries({ queryKey: ["warehouses"] }),
      client.invalidateQueries({ queryKey: ["warehouse-stock"] }),
      client.invalidateQueries({ queryKey: ["stock-transfers"] }),
    ]);
  };

  const createWarehouse = useMutation({
    mutationFn: () =>
      invoke<Warehouse>("create_warehouse", {
        payload: {
          code: newWarehouse.code.trim(),
          nameAr: newWarehouse.nameAr.trim(),
          address: newWarehouse.address.trim() || null,
          phone: null,
        },
      }),
    onSuccess: async () => {
      setNewWarehouse({ code: "", nameAr: "", address: "" });
      await invalidate();
    },
  });

  const createTransfer = useMutation({
    mutationFn: () =>
      invoke<number>("transfer_stock", {
        payload: {
          fromWarehouseId: Number(transfer.fromWarehouseId),
          toWarehouseId: Number(transfer.toWarehouseId),
          notes: transfer.notes.trim() || null,
          items: [{ itemId: Number(transfer.itemId), quantity: Number(transfer.quantity) }],
        },
      }),
    onSuccess: async () => {
      setTransfer((value) => ({ ...value, itemId: "", quantity: "1", notes: "" }));
      await invalidate();
    },
  });

  return (
    <div className="space-y-6 p-6" dir="rtl">
      <header className="space-y-1">
        <h1 className="text-3xl font-semibold tracking-tight">المخازن والتحويلات</h1>
        <p className="text-sm text-muted-foreground">
          أرصدة مستقلة لكل مخزن وتحويلات موثقة بحركات SQLite، مع الحفاظ على إجمالي مخزون الصنف.
        </p>
      </header>

      <section className="grid gap-3 sm:grid-cols-3">
        <div className="rounded-xl border border-border bg-card p-4">
          <p className="text-sm text-muted-foreground">المخازن النشطة</p>
          <p className="mt-2 text-2xl font-bold tabular-nums">{warehouses.length}</p>
        </div>
        <div className="rounded-xl border border-border bg-card p-4">
          <p className="text-sm text-muted-foreground">أصناف لها رصيد أو حد إعادة طلب</p>
          <p className="mt-2 text-2xl font-bold tabular-nums">{stock.length}</p>
        </div>
        <div className="rounded-xl border border-border bg-card p-4">
          <p className="text-sm text-muted-foreground">التحويلات المسجلة</p>
          <p className="mt-2 text-2xl font-bold tabular-nums">{transfers.length}</p>
        </div>
      </section>

      <section className="grid gap-6 xl:grid-cols-2">
        <SectionCard title="إضافة مخزن">
          <form
            className="grid gap-3 sm:grid-cols-3"
            onSubmit={(event) => {
              event.preventDefault();
              createWarehouse.mutate();
            }}
          >
            <input className={field} placeholder="كود المخزن" value={newWarehouse.code} onChange={(event) => setNewWarehouse((v) => ({ ...v, code: event.target.value }))} required />
            <input className={field} placeholder="اسم المخزن" value={newWarehouse.nameAr} onChange={(event) => setNewWarehouse((v) => ({ ...v, nameAr: event.target.value }))} required />
            <input className={field} placeholder="العنوان (اختياري)" value={newWarehouse.address} onChange={(event) => setNewWarehouse((v) => ({ ...v, address: event.target.value }))} />
            <button className={action} type="submit" disabled={createWarehouse.isPending}>
              {createWarehouse.isPending ? "جارٍ الحفظ..." : "إنشاء المخزن"}
            </button>
          </form>
          <div className="mt-4 space-y-2">
            {warehouses.map((warehouse) => (
              <div key={warehouse.id} className="flex items-center justify-between gap-3 rounded-lg border border-border p-3 text-sm">
                <div>
                  <p className="font-semibold">{warehouse.name_ar}</p>
                  <p className="text-xs text-muted-foreground">{warehouse.code}{warehouse.address ? ` · ${warehouse.address}` : ""}</p>
                </div>
                {warehouse.is_main === 1 ? <span className="rounded-full bg-muted px-3 py-1 text-xs">المخزن الرئيسي</span> : null}
              </div>
            ))}
          </div>
        </SectionCard>

        <SectionCard title="تحويل بين المخازن">
          <form
            className="grid gap-3 sm:grid-cols-2"
            onSubmit={(event) => {
              event.preventDefault();
              createTransfer.mutate();
            }}
          >
            <label className="space-y-1 text-xs text-muted-foreground">
              <span>من مخزن</span>
              <select className={field} value={transfer.fromWarehouseId} onChange={(event) => setTransfer((v) => ({ ...v, fromWarehouseId: event.target.value, itemId: "" }))} required>
                <option value="">اختر المصدر</option>
                {warehouses.map((warehouse) => <option key={warehouse.id} value={warehouse.id}>{warehouse.name_ar}</option>)}
              </select>
            </label>
            <label className="space-y-1 text-xs text-muted-foreground">
              <span>إلى مخزن</span>
              <select className={field} value={transfer.toWarehouseId} onChange={(event) => setTransfer((v) => ({ ...v, toWarehouseId: event.target.value }))} required>
                <option value="">اختر الوجهة</option>
                {warehouses.filter((warehouse) => String(warehouse.id) !== transfer.fromWarehouseId).map((warehouse) => <option key={warehouse.id} value={warehouse.id}>{warehouse.name_ar}</option>)}
              </select>
            </label>
            <label className="space-y-1 text-xs text-muted-foreground sm:col-span-2">
              <span>الصنف المتاح بالمخزن المصدر</span>
              <select className={field} value={transfer.itemId} onChange={(event) => setTransfer((v) => ({ ...v, itemId: event.target.value }))} required>
                <option value="">اختر الصنف</option>
                {transferStock.filter((row) => row.quantity > 0).map((row) => (
                  <option key={row.item_id} value={row.item_id}>{row.item_name_ar} — متاح {row.quantity}</option>
                ))}
              </select>
            </label>
            <label className="space-y-1 text-xs text-muted-foreground">
              <span>الكمية</span>
              <input className={field} type="number" min="1" max={selectedStockItem?.quantity ?? undefined} step="1" value={transfer.quantity} onChange={(event) => setTransfer((v) => ({ ...v, quantity: event.target.value }))} required />
            </label>
            <input className={field} placeholder="ملاحظات التحويل" value={transfer.notes} onChange={(event) => setTransfer((v) => ({ ...v, notes: event.target.value }))} />
            <div className="sm:col-span-2">
              <button className={action} type="submit" disabled={createTransfer.isPending || !selectedStockItem || Number(transfer.quantity) <= 0 || Number(transfer.quantity) > (selectedStockItem?.quantity ?? 0)}>
                {createTransfer.isPending ? "جارٍ تنفيذ التحويل..." : "تنفيذ التحويل"}
              </button>
            </div>
          </form>
        </SectionCard>
      </section>

      <SectionCard title="أرصدة المخازن">
        <div className="mb-4 grid gap-3 sm:grid-cols-[minmax(160px,1fr)_minmax(220px,2fr)]">
          <select className={field} value={filterWarehouseId} onChange={(event) => setFilterWarehouseId(event.target.value)}>
            <option value="">كل المخازن</option>
            {warehouses.map((warehouse) => <option key={warehouse.id} value={warehouse.id}>{warehouse.name_ar}</option>)}
          </select>
          <input className={field} placeholder="بحث باسم الصنف أو الباركود" value={search} onChange={(event) => setSearch(event.target.value)} />
        </div>
        <div className="overflow-auto">
          <table className="w-full min-w-[640px] text-right text-sm">
            <thead className="bg-muted text-muted-foreground">
              <tr><th className="p-2">المخزن</th><th className="p-2">الصنف</th><th className="p-2">الباركود</th><th className="p-2">رصيد المخزن</th><th className="p-2">إجمالي الصنف</th><th className="p-2">الحد الأدنى</th></tr>
            </thead>
            <tbody>
              {stock.map((row) => (
                <tr key={`${row.warehouse_id}-${row.item_id}`} className="border-b border-border">
                  <td className="p-2">{row.warehouse_name}</td><td className="p-2">{row.item_name_ar}</td><td className="p-2 font-mono">{row.barcode ?? "—"}</td><td className="p-2 tabular-nums">{row.quantity}</td><td className="p-2 tabular-nums">{row.total_stock}</td><td className="p-2 tabular-nums">{row.min_stock}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {stock.length === 0 ? <p className="p-6 text-center text-sm text-muted-foreground">لا توجد أرصدة لعرضها.</p> : null}
        </div>
      </SectionCard>

      <SectionCard title="سجل التحويلات">
        <div className="overflow-auto">
          <table className="w-full min-w-[680px] text-right text-sm">
            <thead className="bg-muted text-muted-foreground">
              <tr><th className="p-2">رقم التحويل</th><th className="p-2">من</th><th className="p-2">إلى</th><th className="p-2">عدد الأصناف</th><th className="p-2">إجمالي الوحدات</th><th className="p-2">التاريخ</th></tr>
            </thead>
            <tbody>
              {transfers.map((row) => (
                <tr key={row.id} className="border-b border-border">
                  <td className="p-2 font-mono">{row.transfer_no}</td><td className="p-2">{row.from_warehouse_name}</td><td className="p-2">{row.to_warehouse_name}</td><td className="p-2 tabular-nums">{row.item_count}</td><td className="p-2 tabular-nums">{row.total_units}</td><td className="p-2">{row.created_at}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {transfers.length === 0 ? <p className="p-6 text-center text-sm text-muted-foreground">لا توجد تحويلات مسجلة.</p> : null}
        </div>
      </SectionCard>
    </div>
  );
}
