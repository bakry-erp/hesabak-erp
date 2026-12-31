# هيكل وِزان ERP الفعلي

هذا الملف يصف تنظيم المشروع كما هو موجود في حزمة المصدر الكاملة، وليس مجلدات مستقبلية فارغة. جذر المستودع هو جذر محتويات مجلد `Wizan-ERP/` داخل الحزمة؛ لا ينبغي إضافة مجلد `Wizan-ERP/Wizan-ERP` متداخل.

```text
wizan-erp/
├── .github/workflows/              # CI
├── app/
│   ├── main.py                     # FastAPI entrypoint
│   ├── config.py                   # إعدادات البيئة والتطبيق
│   ├── api/
│   │   ├── deps.py
│   │   └── v1/                     # admin, auth, audit, catalog, inventory,
│   │                               # sales, purchasing, ledger, reports, retail...
│   ├── modules/
│   │   ├── identity/                # المستخدمون والصلاحيات والتدقيق
│   │   ├── catalog/                 # الأصناف والضرائب والاستيراد
│   │   ├── inventory/               # المخزون والمستودعات والجرد
│   │   ├── sales/                   # المبيعات وإشعارات المرتجع
│   │   ├── purchasing/              # المشتريات وإشعارات الخصم
│   │   ├── retail/                  # كتالوج التجزئة ومقاسات/ألوان/باركود
│   │   ├── ledger/                  # الأستاذ والترحيل والأرصدة
│   │   ├── cashbank/                # الخزينة والبنوك
│   │   ├── reports/                 # التقارير وتجهيز المخرجات
│   │   ├── reporting/               # مساحة تكامل التقارير
│   │   └── tax/                     # الضرائب
│   └── shared/                     # DB, Base, context, errors, security, UoW...
├── web/
│   ├── public/                     # أصول وخطوط محلية
│   ├── src/
│   │   ├── components/
│   │   ├── pages/                  # Dashboard, Inventory, Invoices, RetailCatalog...
│   │   ├── api.ts
│   │   ├── App.tsx
│   │   ├── i18n.ts
│   │   └── styles.css
│   └── e2e/                        # اختبارات Playwright
├── migrations/
│   ├── env.py
│   └── versions/                   # سلسلة Alembic 0001–0025
├── desktop/
│   ├── host/main.py                # Windows host
│   ├── build.ps1
│   └── installer/wizan.iss
├── deploy/
│   ├── backup/                     # نسخ احتياطي واستعادة وفحوص
│   ├── windows/                    # التثبيت وحزمة Windows
│   └── docker-compose*.yml         # تشغيل الحاويات
├── scripts/                        # فحوص، تهيئة، قبول، نسخ واستعادة
├── tests/
│   ├── integration/
│   ├── unit/
│   └── ...                         # اختبارات أمان وتقارير ومحاسبة
├── docs/
│   ├── assets/
│   ├── 09-decisions/
│   ├── 10-runbooks/
│   └── ...                         # نطاق المنتج، تصميم، خارطة طريق
├── pyproject.toml
├── uv.lock
└── README.md / README.ar.md
```

## قواعد تنظيم إلزامية

1. لا تنشئ وحدات بديلة فارغة إذا كان للمشروع وحدة فعلية تؤدي الغرض نفسه.
2. `app/modules/reports` هو موضع خدمات التقارير الحالية؛ لا تنقلها إلى `reporting` دون تعديل كل imports والاختبارات.
3. `app/modules/retail` يملك منطق كتالوج التجزئة؛ ويرتبط بـ`catalog` و`inventory` ولا ينشئ مخزونًا موازيًا.
4. كل API route في `app/api/v1` يستدعي خدمة module؛ لا تضع قواعد المحاسبة داخل route أو React component.
5. الواجهة في `web/src/pages` تستهلك API من `web/src/api.ts` ولا تتصل بقاعدة البيانات مباشرة.
6. `migrations/versions` هي مصدر تغييرات schema؛ لا تعدل قاعدة قائمة يدويًا دون migration.
7. لا تحذف ملفات أو مجلدات `.gitkeep` أو تعيد تسميتها قبل استيراد المصدر ومقارنة المسارات؛ بعدها تزال المجلدات الوهمية فقط.
8. ملفات التشغيل والتثبيت في `desktop` و`deploy` يجب أن تطابق فعلًا طريقة التشغيل التي يدعمها التطبيق.

## ملاحظة المطابقة

حزمة المصدر التي تمت مراجعتها تحتوي 283 ملفًا. عند فحص `main` في 31 ديسمبر 2026 وُجد 115 blob فقط، منها 73 ملف `.gitkeep`؛ كما غابت ملفات تشغيل أساسية مثل `app/main.py` و`app/config.py` و`app/shared/db.py` و`pyproject.toml` و`uv.lock` و`web/src/App.tsx` و`migrations/env.py`. لذلك كان المستودع هيكلًا تمهيديًا ناقصًا، وليس نسخة متزامنة مع حزمة المصدر.

هذا التوثيق يصحح خريطة الهيكل ويحدد النواقص، لكنه لا يزعم أن ملفات المصدر الـ283 قد رُفعت. لا تعتبر المستودع متطابقًا مع الحزمة قبل استيراد الملفات الفعلية ومقارنة manifest المسارات، ثم تشغيل backend tests وfrontend typecheck/build وmigration checks.
