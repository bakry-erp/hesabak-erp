import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import { relaunch } from "@tauri-apps/plugin-process";
import {
  Database, Download, FileJson, FileSpreadsheet, FolderOpen, Loader2,
  RotateCcw, Upload, HardDrive, Wrench,
} from "lucide-react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import {
  Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { DataImportSection } from "@/modules/settings/DataImportSection";
import { parseAppError } from "@/modules/items/utils";
import { SectionCard } from "@/shared/components/SectionCard";
import { invoke } from "@/shared/utils/invoke";
import { useDbSizeQuery, useVacuumDatabaseMutation } from "@/modules/settings/hooks";
import { formatBytes } from "@/modules/settings/utils";

type BackupInfo = {
  filename: string;
  path: string;
  size_bytes: number;
  created_at: string;
};

type BackupFormat = "sqlite" | "json" | "csv";

const backupDateFormatter = new Intl.DateTimeFormat("ar-EG", {
  dateStyle: "medium",
  timeStyle: "short",
});

const sizeFormatter = new Intl.NumberFormat("ar-EG", { maximumFractionDigits: 1 });

export function BackupSection() {
  const queryClient = useQueryClient();
  const [selectedBackup, setSelectedBackup] = useState<BackupInfo | null>(null);
  const [selectedDirectory, setSelectedDirectory] = useState("");

  const directoryQuery = useQuery({
    queryKey: ["backup-directory"],
    queryFn: () => invoke<string>("get_backup_directory", undefined, { toast: false }),
  });

  useEffect(() => {
    if (directoryQuery.data) setSelectedDirectory(directoryQuery.data);
  }, [directoryQuery.data]);

  const backupsQuery = useQuery({
    queryKey: ["backups"],
    queryFn: () => invoke<BackupInfo[]>("list_backups", undefined, { toast: false }),
  });

  useEffect(() => {
    if (backupsQuery.error) toast.error(parseAppError(backupsQuery.error).message_ar);
  }, [backupsQuery.error]);

  const directoryMutation = useMutation({
    mutationFn: (directoryPath: string) =>
      invoke<string>("set_backup_directory", { directoryPath }, { toast: false }),
    onSuccess: async (path) => {
      setSelectedDirectory(path);
      await queryClient.invalidateQueries({ queryKey: ["backup-directory"] });
      await queryClient.invalidateQueries({ queryKey: ["backups"] });
      toast.success("تم حفظ مجلد النسخ الاحتياطي على هذا الجهاز");
    },
    onError: (error) => toast.error(parseAppError(error).message_ar),
  });

  const backupMutation = useMutation({
    mutationFn: (format: BackupFormat) =>
      invoke<BackupInfo>("trigger_backup", { format }, { toast: false }),
    onSuccess: async (backup) => {
      await queryClient.invalidateQueries({ queryKey: ["backups"] });
      const label = backup.filename.toLowerCase().endsWith(".json")
        ? "JSON" : backup.filename.toLowerCase().endsWith(".csv") ? "CSV" : "SQLite";
      toast.success(`تم إنشاء نسخة ${label} بنجاح`);
    },
    onError: (error) => toast.error(parseAppError(error).message_ar),
  });

  const restoreMutation = useMutation({
    mutationFn: async (backup: BackupInfo) => {
      const restored = await invoke<boolean>("restore_backup", { backupPath: backup.path }, { toast: false });
      if (!restored) throw new Error("Restore failed");
      await relaunch();
    },
    onError: (error) => toast.error(parseAppError(error).message_ar),
  });

  const importMutation = useMutation({
    mutationFn: async ({ filePath, format }: { filePath: string; format: "json" | "sqlite" }) => {
      const command = format === "json" ? "import_json_backup" : "import_sqlite_backup";
      return invoke<boolean>(command, { filePath }, { toast: false });
    },
    onSuccess: async () => {
      toast.success("تم التحقق من النسخة واستيرادها. سيُعاد تشغيل البرنامج الآن.");
      await relaunch();
    },
    onError: (error) => toast.error(parseAppError(error).message_ar),
  });

  const dbSizeQuery = useDbSizeQuery();
  const vacuumMutation = useVacuumDatabaseMutation();

  const chooseDirectory = async () => {
    try {
      const picked = await open({ directory: true, multiple: false });
      if (typeof picked !== "string") return;
      await directoryMutation.mutateAsync(picked);
    } catch (error) {
      toast.error(parseAppError(error).message_ar);
    }
  };

  const importFile = async (format: "json" | "sqlite") => {
    try {
      const picked = await open({
        directory: false,
        multiple: false,
        filters: format === "json"
          ? [{ name: "JSON Backup", extensions: ["json"] }]
          : [{ name: "SQLite Database", extensions: ["db", "sqlite", "sqlite3"] }],
      });
      if (typeof picked !== "string") return;
      const accepted = window.confirm(
        "سيتم إنشاء نسخة أمان تلقائية من قاعدة البيانات الحالية أولاً، ثم استبدال بيانات البرنامج بالنسخة المختارة. هل تريد المتابعة؟",
      );
      if (!accepted) return;
      await importMutation.mutateAsync({ filePath: picked, format });
    } catch (error) {
      toast.error(parseAppError(error).message_ar);
    }
  };

  const backups = backupsQuery.data ?? [];
  const busy = backupMutation.isPending || importMutation.isPending || restoreMutation.isPending;

  return (
    <div className="space-y-6">
      <SectionCard
        title="النسخ الاحتياطي"
        action={
          <Button variant="outline" onClick={() => void chooseDirectory()} disabled={directoryMutation.isPending}>
            {directoryMutation.isPending ? <Loader2 className="animate-spin" /> : <FolderOpen />}
            تحديد مجلد الحفظ
          </Button>
        }
        withHeaderBorder
      >
        <div className="space-y-4">
          <div className="rounded-xl border bg-muted/20 p-4 text-right">
            <div className="mb-1 flex items-center gap-2 text-sm font-semibold">
              <HardDrive className="size-4" />
              مكان حفظ النسخ الاحتياطية
            </div>
            <p className="break-all text-sm text-muted-foreground" dir="ltr">
              {directoryQuery.isLoading ? "جاري قراءة المسار المحفوظ..." : selectedDirectory || "سيستخدم البرنامج مجلد النسخ الافتراضي"}
            </p>
            <p className="mt-2 text-xs text-muted-foreground">
              يُحفظ المجلد المختار داخل إعدادات SQLite، ويظل محددًا بعد إغلاق البرنامج وإعادة تشغيل Windows.
            </p>
          </div>

          <div className="grid gap-3 md:grid-cols-3">
            <Button onClick={() => backupMutation.mutate("sqlite")} disabled={busy}>
              {backupMutation.isPending && backupMutation.variables === "sqlite" ? <Loader2 className="animate-spin" /> : <Database />}
              نسخة SQLite كاملة
            </Button>
            <Button onClick={() => backupMutation.mutate("json")} disabled={busy}>
              {backupMutation.isPending && backupMutation.variables === "json" ? <Loader2 className="animate-spin" /> : <FileJson />}
              نسخة JSON قابلة للنقل
            </Button>
            <Button onClick={() => backupMutation.mutate("csv")} disabled={busy}>
              {backupMutation.isPending && backupMutation.variables === "csv" ? <Loader2 className="animate-spin" /> : <FileSpreadsheet />}
              نسخة CSV للبيانات
            </Button>
          </div>
          <p className="text-xs text-muted-foreground">
            SQLite تحفظ قاعدة البيانات كاملة، وJSON يحفظ الجداول والسجلات لاستعادتها داخل حسابك، وCSV يصدّر كل سجل مع اسم جدوله في ملف واحد.
          </p>
        </div>
      </SectionCard>

      <SectionCard title="استيراد نسخة احتياطية" withHeaderBorder>
        <div className="grid gap-3 md:grid-cols-2">
          <div className="space-y-3 rounded-xl border bg-muted/20 p-4">
            <div className="flex items-center gap-2 font-semibold"><FileJson className="size-4" /> استيراد ملف JSON</div>
            <p className="text-sm text-muted-foreground">استعادة بيانات الجداول من نسخة JSON تم إنشاؤها بواسطة حسابك ERP.</p>
            <Button onClick={() => void importFile("json")} disabled={busy}>
              {importMutation.isPending && importMutation.variables?.format === "json" ? <Loader2 className="animate-spin" /> : <Upload />}
              اختيار ملف JSON
            </Button>
          </div>
          <div className="space-y-3 rounded-xl border bg-muted/20 p-4">
            <div className="flex items-center gap-2 font-semibold"><Database className="size-4" /> استيراد قاعدة SQLite</div>
            <p className="text-sm text-muted-foreground">استيراد ملف قاعدة بيانات SQLite بعد فحص سلامته ووجود الجداول الأساسية.</p>
            <Button onClick={() => void importFile("sqlite")} disabled={busy}>
              {importMutation.isPending && importMutation.variables?.format === "sqlite" ? <Loader2 className="animate-spin" /> : <Upload />}
              اختيار ملف SQLite
            </Button>
          </div>
        </div>
      </SectionCard>

      <SectionCard title="النسخ المحفوظة" withHeaderBorder>
        <div className="overflow-x-auto">
          <table className="min-w-full border-separate border-spacing-0 text-right">
            <thead>
              <tr className="text-sm text-muted-foreground">
                <th className="border-b px-4 py-3 font-medium">اسم الملف</th>
                <th className="border-b px-4 py-3 font-medium">النوع</th>
                <th className="border-b px-4 py-3 font-medium">الحجم</th>
                <th className="border-b px-4 py-3 font-medium">التاريخ</th>
                <th className="border-b px-4 py-3 font-medium">الإجراءات</th>
              </tr>
            </thead>
            <tbody>
              {backupsQuery.isLoading ? (
                <tr><td className="px-4 py-8 text-center text-muted-foreground" colSpan={5}>جاري تحميل النسخ الاحتياطية...</td></tr>
              ) : backups.length === 0 ? (
                <tr><td className="px-4 py-8 text-center text-muted-foreground" colSpan={5}>لا توجد نسخ احتياطية بعد.</td></tr>
              ) : backups.map((backup) => {
                const extension = backup.filename.split(".").pop()?.toLowerCase() ?? "";
                const isRestorable = extension === "db" || extension === "sqlite" || extension === "json";
                const typeLabel = extension === "json" ? "JSON" : extension === "csv" ? "CSV" : "SQLite";
                return (
                  <tr key={backup.path} className="border-b last:border-b-0">
                    <td className="px-4 py-4 font-medium">{backup.filename}</td>
                    <td className="px-4 py-4 text-muted-foreground">{typeLabel}</td>
                    <td className="px-4 py-4 text-muted-foreground">{formatBytes(backup.size_bytes)}</td>
                    <td className="px-4 py-4 text-muted-foreground">{backupDateFormatter.format(new Date(backup.created_at))}</td>
                    <td className="px-4 py-4">
                      <Button variant="outline" size="sm" onClick={() => setSelectedBackup(backup)} disabled={!isRestorable || busy}>
                        <RotateCcw /> {isRestorable ? "استعادة" : "للتصدير فقط"}
                      </Button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </SectionCard>

      <DataImportSection />

      <SectionCard
        title="متقدم"
        action={
          <Button variant="outline" type="button" onClick={() => void vacuumMutation.mutateAsync()} disabled={vacuumMutation.isPending}>
            {vacuumMutation.isPending ? <Loader2 className="animate-spin" /> : <Wrench />}
            تشغيل VACUUM
          </Button>
        }
        withHeaderBorder
      >
        <div className="grid gap-4 md:grid-cols-2">
          <div className="rounded-xl border bg-muted/20 p-4">
            <div className="text-sm text-muted-foreground">حجم قاعدة البيانات</div>
            <div className="mt-2 font-semibold tabular-nums">
              {dbSizeQuery.isLoading ? "جاري التحميل..." : dbSizeQuery.data != null ? formatBytes(dbSizeQuery.data) : "غير متاح"}
            </div>
          </div>
          <div className="rounded-xl border bg-muted/20 p-4">
            <div className="text-sm text-muted-foreground">حالة نظام النسخ</div>
            <div className="mt-2 font-semibold text-emerald-600">محلي — SQLite</div>
            <div className="mt-1 text-xs text-muted-foreground">لا يحتاج اتصالاً بالإنترنت.</div>
          </div>
        </div>
      </SectionCard>

      <RestoreConfirmDialog
        backup={selectedBackup}
        open={Boolean(selectedBackup)}
        onOpenChange={(value) => { if (!value) setSelectedBackup(null); }}
        onConfirm={async () => {
          if (!selectedBackup) return;
          await restoreMutation.mutateAsync(selectedBackup);
          setSelectedBackup(null);
        }}
        isSubmitting={restoreMutation.isPending}
      />
    </div>
  );
}

type RestoreConfirmDialogProps = {
  open: boolean;
  backup: BackupInfo | null;
  onOpenChange: (open: boolean) => void;
  onConfirm: () => Promise<void>;
  isSubmitting: boolean;
};

function RestoreConfirmDialog({ open, backup, onOpenChange, onConfirm, isSubmitting }: RestoreConfirmDialogProps) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-lg">
        <DialogHeader className="text-right">
          <DialogTitle>استعادة نسخة احتياطية</DialogTitle>
          <DialogDescription className="space-y-2 text-right">
            <p>سيتم إنشاء نسخة أمان من قاعدة البيانات الحالية أولاً، ثم استبدال البيانات بالنسخة المختارة.</p>
            <p>سيتم إغلاق البرنامج وإعادة تشغيله تلقائياً بعد نجاح التحقق والاستعادة.</p>
            <p>الملف المحدد: {backup?.filename ?? "-"}</p>
            <p>التاريخ: {backup ? backupDateFormatter.format(new Date(backup.created_at)) : "-"}</p>
          </DialogDescription>
        </DialogHeader>
        <DialogFooter className="flex-row-reverse justify-start gap-2 bg-transparent p-0 pt-2">
          <Button variant="destructive" onClick={() => void onConfirm()} disabled={isSubmitting || !backup}>
            {isSubmitting ? <Loader2 className="animate-spin" /> : null} استعادة
          </Button>
          <Button variant="outline" onClick={() => onOpenChange(false)} disabled={isSubmitting}>إلغاء</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let unitIndex = 0;
  while (value >= 1024 && unitIndex < units.length - 1) { value /= 1024; unitIndex += 1; }
  return `${sizeFormatter.format(value)} ${units[unitIndex]}`;
}
