import { useQuery } from "@tanstack/react-query";
import { CheckCircle2, Copy, Database, HardDrive, RefreshCw, ShieldAlert } from "lucide-react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { SectionCard } from "@/shared/components/SectionCard";
import { invoke } from "@/shared/utils/invoke";

type LocalRuntimeInfo = {
  mode: string;
  storage: string;
  networkRequired: boolean;
  databasePath: string;
  dataDirectory: string;
  fileSizeBytes: number;
  schemaVersion: number;
  journalMode: string;
  integrityCheck: string;
  customers: number;
  items: number;
  invoices: number;
  sessions: number;
};

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let index = 0;
  while (value >= 1024 && index < units.length - 1) { value /= 1024; index += 1; }
  return `${value.toFixed(1)} ${units[index]}`;
}

export function LocalRuntimeStatus() {
  const query = useQuery({
    queryKey: ["local-runtime-info"],
    queryFn: () => invoke<LocalRuntimeInfo>("get_local_runtime_info", undefined, { toast: false }),
    refetchInterval: 60_000,
    retry: 1,
  });
  const info = query.data;
  const healthy = info?.mode === "local_sqlite" && info.integrityCheck === "ok";

  return (
    <SectionCard title="تشغيل محلي وقاعدة البيانات" withHeaderBorder>
      {query.isLoading ? (
        <p className="py-3 text-sm text-muted-foreground">جاري فحص قاعدة البيانات المحلية...</p>
      ) : query.error || !info ? (
        <div className="flex items-start gap-3 rounded-xl border border-destructive/30 bg-destructive/5 p-4 text-sm">
          <ShieldAlert className="mt-0.5 size-5 shrink-0 text-destructive" />
          <div className="min-w-0 space-y-2">
            <p className="font-semibold">تعذر قراءة تشخيص SQLite المحلية</p>
            <p className="text-muted-foreground">
              فشل تقرير الفحص المحلي، وهذا لا يثبت فقدان البيانات أو تلفها. فحص SQLite لا يحتاج إلى الإنترنت؛ راجع رمز الخطأ ثم أعد المحاولة.
            </p>
            {query.error && typeof query.error === "object" && "code" in query.error ? (
              <p className="text-xs text-muted-foreground" dir="ltr">
                Error code: {String((query.error as { code?: unknown }).code ?? "UNKNOWN")}
              </p>
            ) : null}
            <Button
              type="button"
              size="sm"
              variant="outline"
              disabled={query.isFetching}
              onClick={() => void query.refetch()}
            >
              <RefreshCw className={query.isFetching ? "size-3 animate-spin" : "size-3"} />
              إعادة الفحص
            </Button>
          </div>
        </div>
      ) : (
        <div className="space-y-4">
          <div className="flex flex-wrap items-center gap-2">
            <span className={`inline-flex items-center gap-2 rounded-full px-3 py-1 text-sm font-medium ${healthy ? "bg-emerald-500/10 text-emerald-700" : "bg-destructive/10 text-destructive"}`}>
              {healthy ? <CheckCircle2 className="size-4" /> : <ShieldAlert className="size-4" />}
              {healthy ? "قاعدة SQLite المحلية سليمة" : "قاعدة البيانات تحتاج إلى مراجعة"}
            </span>
            <span className="rounded-full bg-muted px-3 py-1 text-xs">{info.storage}</span>
            <span className="rounded-full bg-muted px-3 py-1 text-xs">مخطط v{info.schemaVersion}</span>
          </div>

          <div className="rounded-xl border bg-muted/20 p-4">
            <div className="flex items-center gap-2 text-sm font-semibold"><HardDrive className="size-4" /> مكان البيانات الفعلي على Windows</div>
            <p className="mt-2 break-all text-xs leading-6 text-muted-foreground" dir="ltr">{info.databasePath}</p>
            <Button
              type="button"
              size="sm"
              variant="outline"
              className="mt-2"
              onClick={() => {
                void navigator.clipboard.writeText(info.databasePath).then(
                  () => toast.success("تم نسخ مسار قاعدة البيانات"),
                  () => toast.error("تعذر نسخ المسار"),
                );
              }}
            >
              <Copy className="size-3" /> نسخ المسار
            </Button>
          </div>

          <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <div className="rounded-lg border p-3"><p className="text-xs text-muted-foreground">حجم ملف القاعدة</p><p className="mt-1 font-semibold tabular-nums">{formatBytes(info.fileSizeBytes)}</p></div>
            <div className="rounded-lg border p-3"><p className="text-xs text-muted-foreground">SQLite Journal</p><p className="mt-1 font-semibold">{info.journalMode.toUpperCase()}</p></div>
            <div className="rounded-lg border p-3"><p className="text-xs text-muted-foreground">العملاء / الأصناف</p><p className="mt-1 font-semibold tabular-nums">{info.customers.toLocaleString("ar-EG")} / {info.items.toLocaleString("ar-EG")}</p></div>
            <div className="rounded-lg border p-3"><p className="text-xs text-muted-foreground">الفواتير / الورديات</p><p className="mt-1 font-semibold tabular-nums">{info.invoices.toLocaleString("ar-EG")} / {info.sessions.toLocaleString("ar-EG")}</p></div>
          </div>
          <p className="flex items-center gap-2 text-xs text-muted-foreground">
            <Database className="size-3" />
            لا يحتاج هذا المحرك إلى الإنترنت لقراءة أو حفظ بيانات المبيعات والعملاء والمخزون.
          </p>
        </div>
      )}
    </SectionCard>
  );
}
