import { ModuleFoundationPage } from "@/shared/components/ModuleFoundationPage";
export default function AuditPage() { return <ModuleFoundationPage title="سجل المراجعة" description="سجل محلي تراكمي لتتبع العمليات والتغييرات الحساسة." capabilities={["المستخدم والتوقيت", "نوع العملية والكيان", "لقطات قبل وبعد التعديل", "سجل غير قابل للتعديل من التطبيق"]} />; }
