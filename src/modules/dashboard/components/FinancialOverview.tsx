import { useMemo, useState, type ReactNode } from "react";
import {
  BadgeDollarSign,
  Banknote,
  Boxes,
  CalendarDays,
  CreditCard,
  ReceiptText,
  TrendingDown,
  TrendingUp,
  Wallet,
} from "lucide-react";
import { useQuery } from "@tanstack/react-query";

import { Badge } from "@/components/ui/badge";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { SectionCard } from "@/shared/components/SectionCard";
import { formatEGP } from "@/shared/utils/money";
import { invoke } from "@/shared/utils/invoke";
import { useAuthStore } from "@/store/authSlice";
import type { FinancialOverviewReport } from "@/modules/dashboard/types";

type PeriodPreset = "month" | "year" | "today" | "custom";

function localIsoDate(date: Date): string {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

function startOfMonthIso(date: Date): string {
  return localIsoDate(new Date(date.getFullYear(), date.getMonth(), 1));
}

function startOfYearIso(date: Date): string {
  return localIsoDate(new Date(date.getFullYear(), 0, 1));
}

function MetricCard({
  title,
  value,
  description,
  icon,
  emphasis = "default",
}: {
  title: string;
  value: string;
  description?: string;
  icon: ReactNode;
  emphasis?: "default" | "positive" | "negative";
}) {
  const valueClass =
    emphasis === "negative"
      ? "text-destructive"
      : emphasis === "positive"
        ? "text-emerald-700 dark:text-emerald-300"
        : "text-foreground";

  return (
    <Card>
      <CardContent className="flex min-h-32 items-start justify-between gap-3 p-4">
        <div className="min-w-0 space-y-2">
          <p className="text-sm font-medium text-muted-foreground">{title}</p>
          <p className={`break-words text-xl font-bold tracking-tight ${valueClass}`}>
            {value}
          </p>
          {description ? (
            <p className="text-xs leading-5 text-muted-foreground">{description}</p>
          ) : null}
        </div>
        <div className="flex size-10 shrink-0 items-center justify-center rounded-xl bg-muted text-muted-foreground">
          {icon}
        </div>
      </CardContent>
    </Card>
  );
}

function ProfitLine({
  label,
  value,
  strong = false,
  negative = false,
}: {
  label: string;
  value: number;
  strong?: boolean;
  negative?: boolean;
}) {
  return (
    <div className="flex items-center justify-between gap-4 border-b border-border/70 py-3 last:border-b-0">
      <span className={strong ? "font-semibold" : "text-muted-foreground"}>
        {label}
      </span>
      <span
        className={[
          "shrink-0 tabular-nums",
          strong ? "font-bold" : "font-medium",
          negative || value < 0 ? "text-destructive" : "",
        ].join(" ")}
      >
        {formatEGP(value)}
      </span>
    </div>
  );
}

export function FinancialOverview() {
  const canViewFinancials = useAuthStore((state) => state.canAccess("reports"));
  const [preset, setPreset] = useState<PeriodPreset>("month");
  const today = useMemo(() => new Date(), []);
  const [customFrom, setCustomFrom] = useState(() => startOfMonthIso(new Date()));
  const [customTo, setCustomTo] = useState(() => localIsoDate(new Date()));

  const period = useMemo(() => {
    const end = localIsoDate(new Date());
    if (preset === "today") return { dateFrom: end, dateTo: end };
    if (preset === "year") {
      return { dateFrom: startOfYearIso(today), dateTo: end };
    }
    if (preset === "custom") {
      return { dateFrom: customFrom, dateTo: customTo };
    }
    return { dateFrom: startOfMonthIso(today), dateTo: end };
  }, [preset, today, customFrom, customTo]);

  const financialQuery = useQuery({
    queryKey: ["dashboard-financial-overview", period.dateFrom, period.dateTo],
    enabled: canViewFinancials && period.dateFrom <= period.dateTo,
    queryFn: () =>
      invoke<FinancialOverviewReport>("report_financial_overview", {
        dateFrom: period.dateFrom,
        dateTo: period.dateTo,
      }),
    staleTime: 60 * 1000,
    refetchOnMount: "always",
    refetchOnWindowFocus: true,
  });

  if (!canViewFinancials) return null;

  const report = financialQuery.data;
  const isLoss = (report?.net_profit_millieme ?? 0) < 0;
  const isPeriodInvalid = period.dateFrom > period.dateTo;

  return (
    <div className="space-y-4">
      <SectionCard
        title="الحسابات والربح والخسارة"
        action={
          <div className="flex flex-wrap items-center gap-2">
            <Select value={preset} onValueChange={(value) => setPreset(value as PeriodPreset)}>
              <SelectTrigger dir="rtl" className="w-40">
                <CalendarDays className="ms-2 size-4" />
                <SelectValue />
              </SelectTrigger>
              <SelectContent dir="rtl">
                <SelectItem value="today">اليوم</SelectItem>
                <SelectItem value="month">هذا الشهر</SelectItem>
                <SelectItem value="year">هذه السنة</SelectItem>
                <SelectItem value="custom">فترة مخصصة</SelectItem>
              </SelectContent>
            </Select>
          </div>
        }
      >
        <p className="mb-4 text-sm leading-6 text-muted-foreground">
          الأرقام من القيود المحاسبية المرحلة، وأرصدة العملاء والموردين والنقدية حتى نهاية الفترة.
        </p>
        {preset === "custom" ? (
          <div className="mb-4 grid gap-3 sm:grid-cols-2">
            <label className="space-y-1 text-sm">
              <span className="font-medium text-muted-foreground">من تاريخ</span>
              <Input
                dir="ltr"
                type="date"
                value={customFrom}
                onChange={(event) => setCustomFrom(event.target.value)}
              />
            </label>
            <label className="space-y-1 text-sm">
              <span className="font-medium text-muted-foreground">إلى تاريخ</span>
              <Input
                dir="ltr"
                type="date"
                value={customTo}
                onChange={(event) => setCustomTo(event.target.value)}
              />
            </label>
          </div>
        ) : null}

        {isPeriodInvalid ? (
          <p className="rounded-xl border border-destructive/30 bg-destructive/5 px-4 py-3 text-sm text-destructive">
            تاريخ البداية يجب ألا يتجاوز تاريخ النهاية.
          </p>
        ) : financialQuery.isLoading ? (
          <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
            {Array.from({ length: 8 }).map((_, index) => (
              <div key={index} className="h-32 animate-pulse rounded-xl bg-muted" />
            ))}
          </div>
        ) : financialQuery.isError ? (
          <p className="rounded-xl border border-destructive/30 bg-destructive/5 px-4 py-3 text-sm text-destructive">
            تعذر تحميل التقرير المالي. تحقق من ترحيل قاعدة البيانات ثم أعد المحاولة.
          </p>
        ) : report ? (
          <div className="space-y-5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="text-xs text-muted-foreground">
                الفترة: {period.dateFrom} — {period.dateTo}
              </div>
              {report.has_posted_entries === 1 ? (
                <Badge variant="secondary">مبني على قيود مرحلة</Badge>
              ) : (
                <Badge variant="outline">لا توجد قيود مرحلة في الفترة</Badge>
              )}
            </div>

            <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
              <MetricCard
                title="إجمالي المبيعات"
                value={formatEGP(report.gross_sales_revenue_millieme)}
                icon={<ReceiptText className="size-5" />}
              />
              <MetricCard
                title="صافي المبيعات"
                value={formatEGP(report.net_sales_millieme)}
                description="بعد خصم المردودات والخصومات"
                icon={<BadgeDollarSign className="size-5" />}
              />
              <MetricCard
                title="مجمل الربح"
                value={formatEGP(report.gross_profit_millieme)}
                icon={<TrendingUp className="size-5" />}
                emphasis={report.gross_profit_millieme < 0 ? "negative" : "positive"}
              />
              <MetricCard
                title={isLoss ? "صافي الخسارة" : "صافي الربح"}
                value={formatEGP(Math.abs(report.net_profit_millieme))}
                description={`هامش الربح: ${report.profit_margin_percent.toFixed(1)}٪`}
                icon={isLoss ? <TrendingDown className="size-5" /> : <TrendingUp className="size-5" />}
                emphasis={isLoss ? "negative" : "positive"}
              />
            </div>

            <div className="grid gap-4 xl:grid-cols-2">
              <section className="rounded-xl border border-border p-4">
                <h3 className="mb-2 font-semibold">قائمة الربح والخسارة</h3>
                <ProfitLine label="إيراد المبيعات" value={report.gross_sales_revenue_millieme} />
                <ProfitLine
                  label="مردودات وخصومات المبيعات"
                  value={report.sales_returns_discounts_millieme}
                  negative
                />
                <ProfitLine label="صافي المبيعات" value={report.net_sales_millieme} strong />
                <ProfitLine
                  label="تكلفة البضاعة المباعة"
                  value={report.cost_of_goods_sold_millieme}
                  negative
                />
                <ProfitLine label="مجمل الربح" value={report.gross_profit_millieme} strong />
                <ProfitLine label="الإيرادات الأخرى" value={report.other_income_millieme} />
                <ProfitLine
                  label="المصروفات والخسائر الأخرى"
                  value={report.other_expenses_millieme}
                  negative
                />
                <ProfitLine
                  label={isLoss ? "صافي الخسارة" : "صافي الربح"}
                  value={report.net_profit_millieme}
                  strong
                />
              </section>

              <section className="space-y-3">
                <div className="rounded-xl border border-border p-4">
                  <h3 className="mb-3 font-semibold">المبالغ لك وعليك حتى تاريخ النهاية</h3>
                  <div className="grid gap-3 sm:grid-cols-2">
                    <MetricCard
                      title="مستحقات العملاء"
                      value={formatEGP(report.receivables_millieme)}
                      description="أرصدة مدينة للمنشأة"
                      icon={<CreditCard className="size-5" />}
                    />
                    <MetricCard
                      title="مستحقات الموردين"
                      value={formatEGP(report.payables_millieme)}
                      description="أرصدة دائنة على المنشأة"
                      icon={<Wallet className="size-5" />}
                    />
                    <MetricCard
                      title="النقدية والبنوك"
                      value={formatEGP(report.cash_and_bank_millieme)}
                      description="السيولة المسجلة بدفتر الأستاذ"
                      icon={<Banknote className="size-5" />}
                    />
                    <MetricCard
                      title="قيمة المخزون بالتكلفة"
                      value={formatEGP(report.inventory_cost_value_millieme)}
                      description="قيمة المخزون الحالي، وليست مصروف الفترة"
                      icon={<Boxes className="size-5" />}
                    />
                    <MetricCard
                      title="قيمة المخزون بسعر البيع"
                      value={formatEGP(report.inventory_retail_value_millieme)}
                      description="قيمة تقديرية قبل الخصومات، وليست ربحًا محققًا"
                      icon={<BadgeDollarSign className="size-5" />}
                    />
                  </div>
                </div>
                <p className="text-xs leading-6 text-muted-foreground">
                  الأرصدة في القسم الأيمن أرصدة حتى تاريخ نهاية الفترة، أما الربح والخسارة فيحسبان خلال الفترة المحددة. المخزون معروض بقيمته الحالية وفق متوسط التكلفة.
                </p>
              </section>
            </div>
          </div>
        ) : null}
      </SectionCard>
    </div>
  );
}
