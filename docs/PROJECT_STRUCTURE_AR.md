# الهيكل المستهدف الكامل لوِزان ERP

```text
wizan-erp/
├── .github/workflows/             # CI وفحوصات بناء Windows
├── app/
│   ├── api/v1/                    # واجهات محلية للواجهة
│   ├── core/                      # إعداد التطبيق، دورة الحياة، الأخطاء
│   ├── database/sqlite/            # اتصال SQLite، pragmas، repositories
│   ├── shared/                     # الأمان، الوقت، المال، الترقيم
│   └── modules/
│       ├── identity/                # المستخدمون، الأدوار، الشركات
│       ├── ledger/                  # دفتر الأستاذ والقيود
│       ├── cashbank/                # الخزينة والبنوك
│       ├── catalog/                 # الأصناف والخدمات
│       ├── inventory/               # المخزون والمستودعات
│       ├── sales/                   # المبيعات والمرتجعات
│       ├── purchasing/              # المشتريات والموردون
│       ├── customers/               # العملاء والأرصدة
│       ├── suppliers/               # الموردون
│       ├── expenses/                # المصروفات
│       ├── pos/                     # نقطة البيع
│       ├── hr/                      # الموارد البشرية
│       ├── payroll/                 # الرواتب
│       ├── assets/                  # الأصول الثابتة
│       ├── tax/                     # الضرائب
│       ├── reports/                 # التقارير والطباعة والتصدير
│       ├── settings/                # إعدادات الشركة والتطبيق
│       └── audit/                   # سجل النشاط والمراجعة
├── web/
│   ├── public/fonts/               # خطوط محلية دون CDN
│   └── src/
│       ├── components/
│       ├── hooks/
│       ├── layouts/
│       ├── locales/
│       ├── pages/
│       ├── services/                # عميل API المحلي
│       ├── state/
│       └── styles/
├── desktop/
│   ├── host/                        # تشغيل/إيقاف الخدمة ونافذة Windows
│   ├── runtime/                     # موارد Python المضمّنة
│   ├── resources/                   # أيقونات وخطوط وأصوات محلية
│   └── installer/                   # ملفات المثبت
├── migrations/
│   ├── versions/                    # سلسلة ترحيلات التطبيق
│   └── sqlite/                      # SQL خاص بتهيئة SQLite
├── tests/
│   ├── accounting/
│   ├── database/
│   ├── desktop/
│   ├── integration/
│   ├── offline/
│   ├── security/
│   └── unit/
├── deploy/
│   ├── backup/
│   └── windows/installer/
├── scripts/                         # فحص، بناء، ترحيل، نسخ احتياطي
└── docs/
    ├── architecture/
    ├── decisions/
    ├── guides/
    └── upstream/
```

## ملاحظة
هذا هيكل تنظيمي مستهدف. وجود المجلد لا يعني أن الوحدة نُفذت. تُضاف ملفات المصدر والاختبارات مع تنفيذ كل وحدة، ولا تُترك وحدات وهمية في وصف الإصدار النهائي.
