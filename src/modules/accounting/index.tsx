import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import type { FormEvent } from "react";

import { SectionCard } from "@/shared/components/SectionCard";
import { invoke } from "@/shared/utils/invoke";

type ChartAccount = {
  id: number;
  code: string;
  name_ar: string;
  name_en: string | null;
  account_type: string;
  parent_id: number | null;
  is_control: number;
  is_active: number;
  created_at: string;
};

type FiscalPeriod = {
  id: number;
  name: string;
  starts_on: string;
  ends_on: string;
  status: string;
};

type JournalEntry = {
  id: number;
  entry_no: string;
  entry_date: string;
  description: string;
  source_type: string;
  source_id: number | null;
  period_id: number | null;
  status: string;
  reversal_of: number | null;
  posted_at: string | null;
  created_at: string;
  total_debit_millieme: number;
  total_credit_millieme: number;
};

type TrialBalanceRow = {
  account_id: number;
  code: string;
  name_ar: string;
  account_type: string;
  total_debit_millieme: number;
  total_credit_millieme: number;
  debit_balance_millieme: number;
  credit_balance_millieme: number;
};

type DraftLine = {
  accountId: string;
  debit: string;
  credit: string;
  description: string;
};

const ACCOUNT_TYPES = [
  { value: "asset", label: "أصول" },
  { value: "liability", label: "خصوم" },
  { value: "equity", label: "حقوق ملكية" },
  { value: "revenue", label: "إيرادات" },
  { value: "expense", label: "مصروفات" },
] as const;

const money = (millieme: number) =>
  new Intl.NumberFormat("ar-EG", {
    style: "currency",
    currency: "EGP",
    minimumFractionDigits: 2,
    maximumFractionDigits: 3,
  }).format(millieme / 1000);

const toMillieme = (value: string) => {
  const amount = Number(value);
  return Number.isFinite(amount) ? Math.round(amount * 1000) : 0;
};

const inputClass =
  "min-h-11 w-full rounded-lg border border-input bg-background px-3 py-2 text-sm outline-none transition focus:border-primary focus:ring-2 focus:ring-primary/15";

const buttonClass =
  "rounded-lg bg-primary px-4 py-2.5 text-sm font-semibold text-primary-foreground transition hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-50";

function EmptyState({ children }: { children: string }) {
  return (
    <p className="rounded-xl border border-dashed border-border px-4 py-8 text-center text-sm text-muted-foreground">
      {children}
    </p>
  );
}

export default function AccountingPage() {
  const queryClient = useQueryClient();
  const today = new Date().toISOString().slice(0, 10);
  const year = new Date().getFullYear();

  const [accountDraft, setAccountDraft] = useState({
    code: "",
    nameAr: "",
    accountType: "asset",
  });
  const [periodDraft, setPeriodDraft] = useState({
    name: `السنة المالية ${year}`,
    startsOn: `${year}-01-01`,
    endsOn: `${year}-12-31`,
  });
  const [entryDraft, setEntryDraft] = useState({
    entryDate: today,
    description: "",
    periodId: "",
  });
  const [lines, setLines] = useState<DraftLine[]>([
    { accountId: "", debit: "", credit: "", description: "" },
    { accountId: "", debit: "", credit: "", description: "" },
  ]);

  const accountsQuery = useQuery({
    queryKey: ["accounting", "accounts"],
    queryFn: () => invoke<ChartAccount[]>("list_chart_accounts"),
  });
  const periodsQuery = useQuery({
    queryKey: ["accounting", "periods"],
    queryFn: () => invoke<FiscalPeriod[]>("list_fiscal_periods"),
  });
  const entriesQuery = useQuery({
    queryKey: ["accounting", "entries"],
    queryFn: () => invoke<JournalEntry[]>("list_journal_entries"),
  });
  const trialBalanceQuery = useQuery({
    queryKey: ["accounting", "trial-balance"],
    queryFn: () => invoke<TrialBalanceRow[]>("get_trial_balance"),
  });

  const accounts = accountsQuery.data ?? [];
  const periods = periodsQuery.data ?? [];
  const entries = entriesQuery.data ?? [];
  const trialRows = trialBalanceQuery.data ?? [];

  const accountMutation = useMutation({
    mutationFn: () =>
      invoke<ChartAccount>("create_chart_account", {
        payload: {
          code: accountDraft.code.trim(),
          nameAr: accountDraft.nameAr.trim(),
          accountType: accountDraft.accountType,
          nameEn: null,
          parentId: null,
          isControl: false,
        },
      }),
    onSuccess: async () => {
      setAccountDraft({ code: "", nameAr: "", accountType: "asset" });
      await queryClient.invalidateQueries({ queryKey: ["accounting", "accounts"] });
    },
  });

  const periodMutation = useMutation({
    mutationFn: () => invoke<FiscalPeriod>("create_fiscal_period", { payload: periodDraft }),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: ["accounting", "periods"] });
    },
  });

  const journalMutation = useMutation({
    mutationFn: () =>
      invoke<number>("create_journal_entry", {
        payload: {
          entryDate: entryDraft.entryDate,
          description: entryDraft.description.trim(),
          periodId: Number(entryDraft.periodId),
          lines: lines.map((line) => ({
            accountId: Number(line.accountId),
            debitMillieme: toMillieme(line.debit),
            creditMillieme: toMillieme(line.credit),
            description: line.description.trim() || null,
          })),
        },
      }),
    onSuccess: async () => {
      setEntryDraft((current) => ({ ...current, description: "" }));
      setLines([
        { accountId: "", debit: "", credit: "", description: "" },
        { accountId: "", debit: "", credit: "", description: "" },
      ]);
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: ["accounting", "entries"] }),
        queryClient.invalidateQueries({ queryKey: ["accounting", "trial-balance"] }),
      ]);
    },
  });

  const postMutation = useMutation({
    mutationFn: (entryId: number) => invoke<boolean>("post_journal_entry", { entryId }),
    onSuccess: async () => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: ["accounting", "entries"] }),
        queryClient.invalidateQueries({ queryKey: ["accounting", "trial-balance"] }),
      ]);
    },
  });

  const debitTotal = lines.reduce((sum, line) => sum + toMillieme(line.debit), 0);
  const creditTotal = lines.reduce((sum, line) => sum + toMillieme(line.credit), 0);
  const trialDebit = trialRows.reduce((sum, row) => sum + row.debit_balance_millieme, 0);
  const trialCredit = trialRows.reduce((sum, row) => sum + row.credit_balance_millieme, 0);

  const updateLine = (index: number, field: keyof DraftLine, value: string) => {
    setLines((current) =>
      current.map((line, lineIndex) =>
        lineIndex === index ? { ...line, [field]: value } : line,
      ),
    );
  };

  const submitAccount = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    accountMutation.mutate();
  };

  const submitPeriod = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    periodMutation.mutate();
  };

  const submitJournal = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    journalMutation.mutate();
  };

  return (
    <div className="space-y-6 p-6" dir="rtl">
      <header className="space-y-1">
        <h1 className="text-3xl font-semibold tracking-tight">المحاسبة العامة</h1>
        <p className="text-sm text-muted-foreground">
          دليل الحسابات والفترات المالية والقيود اليومية وميزان المراجعة المحلي.
        </p>
      </header>

      <SectionCard title="إدخال أرصدة المحل الحالية (قيد افتتاحي)">
        <div className="space-y-3 text-sm leading-7 text-muted-foreground">
          <p>
            عند بدء استخدام حسابك ERP، أدخل الأرصدة الموجودة بالفعل في دفاتر المحل بتاريخ بداية التشغيل من خلال قيد يومية واحد متوازن، ثم رحّله بعد المراجعة.
          </p>
          <div className="grid gap-3 md:grid-cols-2">
            <div className="rounded-lg border border-border bg-muted/40 p-3">
              <strong className="text-foreground">أرصدة مدينة (مدين)</strong>
              <p>الخزينة والبنوك والمخزون بالتكلفة والأصول الأخرى. أدخل كل عميل برصيده في صفحة العملاء.</p>
            </div>
            <div className="rounded-lg border border-border bg-muted/40 p-3">
              <strong className="text-foreground">أرصدة دائنة (دائن)</strong>
              <p>القروض والضرائب والخصوم الأخرى ورأس المال. أدخل كل مورد برصيده في صفحة الموردين.</p>
            </div>
          </div>
          <p>
            سجّل أرصدة العملاء والموردين في بطاقاتهم أولاً؛ التطبيق يرحّلها تلقائيًا إلى دفتر الأستاذ. لا تُكرر إجماليات العملاء أو الموردين داخل هذا القيد العام. أدخل كميات الملابس الفعلية أيضًا في المخزون، مع المقاس واللون والباركود وسعر التكلفة؛ قيمة المخزون التي تظهر في لوحة التحكم تُحسب من الكميات الحالية ومتوسط التكلفة. اجعل إجمالي المدين مساويًا لإجمالي الدائن، ولا تسجل رصيد الخزينة أو رأس المال كإيراد مبيعات.
          </p>
          <p className="text-xs">
            ملاحظة: القيد الافتتاحي يثبت أرصدة البداية فقط، ولا يُنشئ فواتير بيع أو شراء تاريخية ولا يغيّر تاريخ الأرباح والخسائر.
          </p>
        </div>
      </SectionCard>

      <section className="grid gap-3 sm:grid-cols-3">
        <div className="rounded-xl border border-border bg-card p-4">
          <p className="text-sm text-muted-foreground">عدد الحسابات النشطة</p>
          <p className="mt-2 text-2xl font-bold tabular-nums">
            {accounts.filter((account) => account.is_active === 1).length}
          </p>
        </div>
        <div className="rounded-xl border border-border bg-card p-4">
          <p className="text-sm text-muted-foreground">إجمالي مدين ميزان المراجعة</p>
          <p className="mt-2 text-xl font-bold tabular-nums">{money(trialDebit)}</p>
        </div>
        <div className="rounded-xl border border-border bg-card p-4">
          <p className="text-sm text-muted-foreground">إجمالي دائن ميزان المراجعة</p>
          <p className="mt-2 text-xl font-bold tabular-nums">{money(trialCredit)}</p>
        </div>
      </section>

      <section className="grid gap-6 xl:grid-cols-2">
        <SectionCard title="دليل الحسابات">
          <form onSubmit={submitAccount} className="grid gap-3 sm:grid-cols-3">
            <input
              className={inputClass}
              aria-label="كود الحساب"
              placeholder="كود الحساب"
              value={accountDraft.code}
              onChange={(event) => setAccountDraft((current) => ({ ...current, code: event.target.value }))}
              required
            />
            <input
              className={inputClass}
              aria-label="اسم الحساب"
              placeholder="اسم الحساب"
              value={accountDraft.nameAr}
              onChange={(event) => setAccountDraft((current) => ({ ...current, nameAr: event.target.value }))}
              required
            />
            <select
              className={inputClass}
              aria-label="نوع الحساب"
              value={accountDraft.accountType}
              onChange={(event) => setAccountDraft((current) => ({ ...current, accountType: event.target.value }))}
            >
              {ACCOUNT_TYPES.map((type) => (
                <option key={type.value} value={type.value}>{type.label}</option>
              ))}
            </select>
            <button className={buttonClass} type="submit" disabled={accountMutation.isPending}>
              {accountMutation.isPending ? "جارٍ الحفظ..." : "إضافة حساب"}
            </button>
          </form>

          <div className="mt-4 max-h-80 overflow-auto">
            {accountsQuery.isLoading ? (
              <EmptyState>جارٍ تحميل دليل الحسابات...</EmptyState>
            ) : accounts.length === 0 ? (
              <EmptyState>لا توجد حسابات بعد. ابدأ بإضافة الحسابات الأساسية للنشاط.</EmptyState>
            ) : (
              <table className="w-full text-right text-sm">
                <thead className="sticky top-0 bg-muted text-muted-foreground">
                  <tr>
                    <th className="p-2">الكود</th>
                    <th className="p-2">الحساب</th>
                    <th className="p-2">النوع</th>
                    <th className="p-2">الحالة</th>
                  </tr>
                </thead>
                <tbody>
                  {accounts.map((account) => (
                    <tr key={account.id} className="border-b border-border">
                      <td className="p-2 font-mono">{account.code}</td>
                      <td className="p-2">{account.name_ar}</td>
                      <td className="p-2">{ACCOUNT_TYPES.find((type) => type.value === account.account_type)?.label ?? account.account_type}</td>
                      <td className="p-2">{account.is_active === 1 ? "نشط" : "موقوف"}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
        </SectionCard>

        <SectionCard title="الفترات المالية">
          <form onSubmit={submitPeriod} className="grid gap-3 sm:grid-cols-2">
            <input
              className={inputClass}
              aria-label="اسم الفترة"
              placeholder="اسم الفترة المالية"
              value={periodDraft.name}
              onChange={(event) => setPeriodDraft((current) => ({ ...current, name: event.target.value }))}
              required
            />
            <div className="flex items-center text-xs text-muted-foreground">
              لا يسمح النظام بتداخل فترتين ماليتين.
            </div>
            <label className="space-y-1 text-xs text-muted-foreground">
              <span>من</span>
              <input
                className={inputClass}
                type="date"
                value={periodDraft.startsOn}
                onChange={(event) => setPeriodDraft((current) => ({ ...current, startsOn: event.target.value }))}
                required
              />
            </label>
            <label className="space-y-1 text-xs text-muted-foreground">
              <span>إلى</span>
              <input
                className={inputClass}
                type="date"
                value={periodDraft.endsOn}
                onChange={(event) => setPeriodDraft((current) => ({ ...current, endsOn: event.target.value }))}
                required
              />
            </label>
            <button className={buttonClass} type="submit" disabled={periodMutation.isPending}>
              {periodMutation.isPending ? "جارٍ الحفظ..." : "إنشاء فترة مالية"}
            </button>
          </form>
          <div className="mt-4 space-y-2">
            {periods.length === 0 ? (
              <EmptyState>أنشئ فترة مالية مفتوحة قبل تسجيل أو ترحيل القيود.</EmptyState>
            ) : periods.map((period) => (
              <div key={period.id} className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border p-3 text-sm">
                <span className="font-medium">{period.name}</span>
                <span className="text-muted-foreground">{period.starts_on} — {period.ends_on}</span>
                <span className={period.status === "open" ? "text-emerald-600" : "text-muted-foreground"}>
                  {period.status === "open" ? "مفتوحة" : "مغلقة"}
                </span>
              </div>
            ))}
          </div>
        </SectionCard>
      </section>

      <SectionCard title="إضافة قيد يومية">
        {periods.filter((period) => period.status === "open").length === 0 ? (
          <EmptyState>لا توجد فترة مالية مفتوحة. أنشئ فترة أولًا حتى تتمكن من تسجيل القيود.</EmptyState>
        ) : accounts.filter((account) => account.is_active === 1).length < 2 ? (
          <EmptyState>أضف حسابين نشطين على الأقل قبل إنشاء قيد يومية.</EmptyState>
        ) : (
          <form onSubmit={submitJournal} className="space-y-4">
            <div className="grid gap-3 md:grid-cols-3">
              <label className="space-y-1 text-xs text-muted-foreground">
                <span>تاريخ القيد</span>
                <input className={inputClass} type="date" value={entryDraft.entryDate} onChange={(event) => setEntryDraft((current) => ({ ...current, entryDate: event.target.value }))} required />
              </label>
              <label className="space-y-1 text-xs text-muted-foreground">
                <span>الفترة المالية</span>
                <select className={inputClass} value={entryDraft.periodId} onChange={(event) => setEntryDraft((current) => ({ ...current, periodId: event.target.value }))} required>
                  <option value="">اختر الفترة</option>
                  {periods.filter((period) => period.status === "open").map((period) => (
                    <option key={period.id} value={period.id}>{period.name}</option>
                  ))}
                </select>
              </label>
              <label className="space-y-1 text-xs text-muted-foreground">
                <span>وصف القيد</span>
                <input className={inputClass} value={entryDraft.description} onChange={(event) => setEntryDraft((current) => ({ ...current, description: event.target.value }))} placeholder="سبب القيد أو تفاصيله" required />
              </label>
            </div>

            <div className="space-y-2">
              {lines.map((line, index) => (
                <div key={index} className="grid gap-2 rounded-lg border border-border p-3 md:grid-cols-[minmax(180px,2fr)_1fr_1fr_minmax(130px,1fr)]">
                  <select className={inputClass} value={line.accountId} onChange={(event) => updateLine(index, "accountId", event.target.value)} required aria-label={`حساب السطر ${index + 1}`}>
                    <option value="">اختر الحساب</option>
                    {accounts.filter((account) => account.is_active === 1).map((account) => (
                      <option key={account.id} value={account.id}>{account.code} — {account.name_ar}</option>
                    ))}
                  </select>
                  <input className={inputClass} type="number" min="0" step="0.001" placeholder="مدين جنيه" value={line.debit} onChange={(event) => updateLine(index, "debit", event.target.value)} />
                  <input className={inputClass} type="number" min="0" step="0.001" placeholder="دائن جنيه" value={line.credit} onChange={(event) => updateLine(index, "credit", event.target.value)} />
                  <input className={inputClass} placeholder="بيان السطر" value={line.description} onChange={(event) => updateLine(index, "description", event.target.value)} />
                </div>
              ))}
              <div className="flex flex-wrap items-center justify-between gap-3">
                <button type="button" className="rounded-lg border border-border px-3 py-2 text-sm" onClick={() => setLines((current) => [...current, { accountId: "", debit: "", credit: "", description: "" }])}>
                  + إضافة سطر
                </button>
                <div className="flex flex-wrap gap-4 text-sm tabular-nums">
                  <span>المدين: <strong>{money(debitTotal)}</strong></span>
                  <span>الدائن: <strong>{money(creditTotal)}</strong></span>
                  <span className={debitTotal === creditTotal && debitTotal > 0 ? "font-semibold text-emerald-600" : "font-semibold text-destructive"}>
                    {debitTotal === creditTotal && debitTotal > 0 ? "القيد متوازن" : "القيد غير متوازن"}
                  </span>
                </div>
                <button className={buttonClass} type="submit" disabled={journalMutation.isPending || debitTotal <= 0 || debitTotal !== creditTotal}>
                  {journalMutation.isPending ? "جارٍ حفظ القيد..." : "حفظ القيد كمسودة"}
                </button>
              </div>
            </div>
          </form>
        )}
      </SectionCard>

      <SectionCard title="القيود اليومية">
        {entriesQuery.isLoading ? (
          <EmptyState>جارٍ تحميل القيود...</EmptyState>
        ) : entries.length === 0 ? (
          <EmptyState>لا توجد قيود يومية مسجلة.</EmptyState>
        ) : (
          <div className="overflow-auto">
            <table className="w-full min-w-[720px] text-right text-sm">
              <thead className="bg-muted text-muted-foreground">
                <tr>
                  <th className="p-2">رقم القيد</th>
                  <th className="p-2">التاريخ</th>
                  <th className="p-2">البيان</th>
                  <th className="p-2">مدين</th>
                  <th className="p-2">دائن</th>
                  <th className="p-2">الحالة</th>
                  <th className="p-2">الإجراء</th>
                </tr>
              </thead>
              <tbody>
                {entries.map((entry) => (
                  <tr key={entry.id} className="border-b border-border">
                    <td className="p-2 font-mono">{entry.entry_no}</td>
                    <td className="p-2">{entry.entry_date}</td>
                    <td className="p-2">{entry.description}</td>
                    <td className="p-2 tabular-nums">{money(entry.total_debit_millieme)}</td>
                    <td className="p-2 tabular-nums">{money(entry.total_credit_millieme)}</td>
                    <td className="p-2">{entry.status === "posted" ? "مرحّل" : entry.status === "draft" ? "مسودة" : "معكوس"}</td>
                    <td className="p-2">
                      {entry.status === "draft" ? (
                        <button className="rounded-md border border-border px-3 py-1.5 text-xs font-semibold" type="button" onClick={() => postMutation.mutate(entry.id)} disabled={postMutation.isPending}>
                          ترحيل
                        </button>
                      ) : "—"}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </SectionCard>

      <SectionCard title="ميزان المراجعة">
        {trialBalanceQuery.isLoading ? (
          <EmptyState>جارٍ إعداد ميزان المراجعة...</EmptyState>
        ) : trialRows.length === 0 ? (
          <EmptyState>لا توجد حسابات لعرضها في ميزان المراجعة.</EmptyState>
        ) : (
          <div className="overflow-auto">
            <table className="w-full min-w-[680px] text-right text-sm">
              <thead className="bg-muted text-muted-foreground">
                <tr>
                  <th className="p-2">كود الحساب</th>
                  <th className="p-2">اسم الحساب</th>
                  <th className="p-2">إجمالي المدين</th>
                  <th className="p-2">إجمالي الدائن</th>
                  <th className="p-2">رصيد مدين</th>
                  <th className="p-2">رصيد دائن</th>
                </tr>
              </thead>
              <tbody>
                {trialRows.map((row) => (
                  <tr key={row.account_id} className="border-b border-border">
                    <td className="p-2 font-mono">{row.code}</td>
                    <td className="p-2">{row.name_ar}</td>
                    <td className="p-2 tabular-nums">{money(row.total_debit_millieme)}</td>
                    <td className="p-2 tabular-nums">{money(row.total_credit_millieme)}</td>
                    <td className="p-2 tabular-nums">{money(row.debit_balance_millieme)}</td>
                    <td className="p-2 tabular-nums">{money(row.credit_balance_millieme)}</td>
                  </tr>
                ))}
              </tbody>
              <tfoot className="bg-muted font-semibold">
                <tr>
                  <td className="p-2" colSpan={4}>إجمالي الأرصدة</td>
                  <td className="p-2 tabular-nums">{money(trialDebit)}</td>
                  <td className="p-2 tabular-nums">{money(trialCredit)}</td>
                </tr>
              </tfoot>
            </table>
          </div>
        )}
      </SectionCard>
    </div>
  );
}
