import { ShieldCheck, Database, ClipboardList } from "lucide-react";

type Props = {
  title: string;
  description: string;
  capabilities: string[];
};

export function ModuleFoundationPage({ title, description, capabilities }: Props) {
  return (
    <div dir="rtl" className="space-y-6 p-6">
      <header className="space-y-2">
        <h1 className="text-3xl font-bold tracking-tight">{title}</h1>
        <p className="max-w-3xl text-sm text-muted-foreground">{description}</p>
      </header>
      <section className="grid gap-4 md:grid-cols-3">
        <div className="rounded-xl border bg-card p-5">
          <Database className="mb-3 h-6 w-6 text-primary" />
          <h2 className="font-semibold">تخزين محلي</h2>
          <p className="mt-2 text-sm text-muted-foreground">بيانات الوحدة ضمن قاعدة SQLite المحلية، دون خدمة سحابية.</p>
        </div>
        <div className="rounded-xl border bg-card p-5">
          <ShieldCheck className="mb-3 h-6 w-6 text-primary" />
          <h2 className="font-semibold">سلامة البيانات</h2>
          <p className="mt-2 text-sm text-muted-foreground">علاقات وقيود قاعدة بيانات مع سجل تدقيق حيث ينطبق.</p>
        </div>
        <div className="rounded-xl border bg-card p-5">
          <ClipboardList className="mb-3 h-6 w-6 text-primary" />
          <h2 className="font-semibold">نطاق الوحدة</h2>
          <ul className="mt-2 list-inside list-disc space-y-1 text-sm text-muted-foreground">
            {capabilities.map((item) => <li key={item}>{item}</li>)}
          </ul>
        </div>
      </section>
      <div className="rounded-xl border border-dashed p-5 text-sm text-muted-foreground">
        تم تجهيز أساس البيانات المحلي لهذه الوحدة. شاشات الإدخال والاعتماد والتقارير وربط القيود تُفعّل بعد استكمال خدماتها واختبارها؛ لا تُعرض هنا عمليات وهمية أو أرقام تجريبية.
      </div>
    </div>
  );
}
