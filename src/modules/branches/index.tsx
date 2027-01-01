import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Building2, Loader2, Pencil, Plus, Power } from "lucide-react";

import { Button } from "@/components/ui/button";
import { SectionCard } from "@/shared/components/SectionCard";
import { invoke } from "@/shared/utils/invoke";

type Branch = {
  id: number;
  code: string;
  name_ar: string;
  address: string | null;
  phone: string | null;
  is_main: number;
  is_active: number;
  created_at: string;
};

type BranchForm = {
  id: number | null;
  code: string;
  nameAr: string;
  address: string;
  phone: string;
};

const emptyForm: BranchForm = {
  id: null,
  code: "",
  nameAr: "",
  address: "",
  phone: "",
};
const field =
  "min-h-10 w-full rounded-lg border border-input bg-background px-3 py-2 text-sm outline-none focus:border-primary focus:ring-2 focus:ring-primary/15";

export default function BranchesPage() {
  const client = useQueryClient();
  const [form, setForm] = useState<BranchForm>(emptyForm);

  const branchesQuery = useQuery({
    queryKey: ["branches"],
    queryFn: () => invoke<Branch[]>("list_branches"),
  });
  const branches = branchesQuery.data ?? [];

  const saveMutation = useMutation({
    mutationFn: () => {
      const payload = {
        code: form.code.trim(),
        nameAr: form.nameAr.trim(),
        address: form.address.trim() || null,
        phone: form.phone.trim() || null,
      };
      return form.id
        ? invoke<Branch>("update_branch", { payload: { ...payload, id: form.id } })
        : invoke<Branch>("create_branch", { payload });
    },
    onSuccess: async () => {
      setForm(emptyForm);
      await client.invalidateQueries({ queryKey: ["branches"] });
    },
  });

  const activeMutation = useMutation({
    mutationFn: (branch: Branch) =>
      invoke<boolean>("set_branch_active", {
        branchId: branch.id,
        isActive: branch.is_active !== 1,
      }),
    onSuccess: async () => {
      await client.invalidateQueries({ queryKey: ["branches"] });
    },
  });

  const beginEdit = (branch: Branch) => {
    setForm({
      id: branch.id,
      code: branch.code,
      nameAr: branch.name_ar,
      address: branch.address ?? "",
      phone: branch.phone ?? "",
    });
  };

  return (
    <div dir="rtl" className="space-y-6 p-6">
      <header className="flex items-start gap-3">
        <div className="rounded-xl bg-primary/10 p-3 text-primary"><Building2 className="h-6 w-6" /></div>
        <div>
          <h1 className="text-3xl font-semibold tracking-tight">إدارة الفروع</h1>
          <p className="mt-1 text-sm text-muted-foreground">إدارة بيانات الفروع وحالتها محليًا، مع حماية الفرع الرئيسي من الإيقاف.</p>
        </div>
      </header>

      <SectionCard title={form.id ? "تعديل بيانات الفرع" : "إضافة فرع جديد"}>
        <form
          className="grid gap-3 md:grid-cols-2"
          onSubmit={(event) => {
            event.preventDefault();
            saveMutation.mutate();
          }}
        >
          <label className="space-y-1 text-sm">
            <span>كود الفرع *</span>
            <input className={field} value={form.code} onChange={(event) => setForm((v) => ({ ...v, code: event.target.value }))} required maxLength={30} />
          </label>
          <label className="space-y-1 text-sm">
            <span>اسم الفرع *</span>
            <input className={field} value={form.nameAr} onChange={(event) => setForm((v) => ({ ...v, nameAr: event.target.value }))} required maxLength={120} />
          </label>
          <label className="space-y-1 text-sm">
            <span>العنوان</span>
            <input className={field} value={form.address} onChange={(event) => setForm((v) => ({ ...v, address: event.target.value }))} />
          </label>
          <label className="space-y-1 text-sm">
            <span>رقم الهاتف</span>
            <input className={field} value={form.phone} onChange={(event) => setForm((v) => ({ ...v, phone: event.target.value }))} />
          </label>
          <div className="flex flex-wrap gap-2 md:col-span-2">
            <Button type="submit" disabled={saveMutation.isPending || !form.code.trim() || !form.nameAr.trim()}>
              {saveMutation.isPending ? <Loader2 className="h-4 w-4 animate-spin" /> : <Plus className="h-4 w-4" />}
              {form.id ? "حفظ التعديلات" : "إضافة الفرع"}
            </Button>
            {form.id ? <Button type="button" variant="outline" onClick={() => setForm(emptyForm)}>إلغاء التعديل</Button> : null}
          </div>
        </form>
      </SectionCard>

      <SectionCard title={`الفروع المسجلة (${branches.length})`}>
        {branchesQuery.isLoading ? (
          <p className="py-8 text-center text-sm text-muted-foreground">جارٍ تحميل الفروع...</p>
        ) : branchesQuery.isError ? (
          <p className="py-8 text-center text-sm text-destructive">تعذر تحميل بيانات الفروع.</p>
        ) : branches.length === 0 ? (
          <p className="py-8 text-center text-sm text-muted-foreground">لا توجد فروع مسجلة.</p>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full min-w-[680px] text-right text-sm">
              <thead><tr className="border-b text-muted-foreground">
                <th className="px-3 py-3 font-medium">الكود</th>
                <th className="px-3 py-3 font-medium">اسم الفرع</th>
                <th className="px-3 py-3 font-medium">الهاتف</th>
                <th className="px-3 py-3 font-medium">الحالة</th>
                <th className="px-3 py-3 font-medium">الإجراءات</th>
              </tr></thead>
              <tbody>
                {branches.map((branch) => (
                  <tr key={branch.id} className="border-b last:border-0">
                    <td className="px-3 py-3 font-mono">{branch.code}</td>
                    <td className="px-3 py-3 font-medium">
                      {branch.name_ar}
                      {branch.is_main === 1 ? <span className="mr-2 rounded-full bg-primary/10 px-2 py-1 text-xs text-primary">رئيسي</span> : null}
                    </td>
                    <td className="px-3 py-3 text-muted-foreground">{branch.phone || "—"}</td>
                    <td className="px-3 py-3">{branch.is_active === 1 ? "نشط" : "متوقف"}</td>
                    <td className="px-3 py-3">
                      <div className="flex gap-2">
                        <Button size="sm" variant="outline" onClick={() => beginEdit(branch)}><Pencil className="h-4 w-4" /> تعديل</Button>
                        {branch.is_main !== 1 ? (
                          <Button size="sm" variant="outline" disabled={activeMutation.isPending} onClick={() => activeMutation.mutate(branch)}>
                            <Power className="h-4 w-4" /> {branch.is_active === 1 ? "إيقاف" : "تفعيل"}
                          </Button>
                        ) : null}
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </SectionCard>
    </div>
  );
}
