# تقرير مطابقة حزمة المصدر مع GitHub

تاريخ الفحص: 2026-12-31
المستودع: `bakry-erp/wizan-erp`
الفرع المرجعي: `main`
حزمة المصدر التي تمت مراجعتها: `Wizan-ERP/` داخل ملف ZIP المرفق.

## النتيجة

| البند | العدد |
|---|---:|
| ملفات الحزمة | 283 |
| عناصر Git المسجلة في main (blobs) | 115 |
| ملفات placeholder من نوع .gitkeep في main | 73 |
| ملفات فعلية مسجلة في main | 42 |

الأرقام تخص لقطة الفحص المذكورة أعلاه. وجود ملف في الحزمة لا يعني تلقائيًا أنه صالح للتشغيل في بيئة SQLite؛ يجب الحفاظ على مصدره ثم تنفيذ تحويل قاعدة البيانات كعمل منفصل قابل للاختبار.

## ملفات أساسية موجودة في الحزمة وغائبة عن main

- `app/main.py`
- `app/config.py`
- `app/shared/db.py`
- `app/shared/base.py`
- `app/modules/catalog/models.py`
- `app/modules/inventory/models.py`
- `app/modules/sales/models.py`
- `web/src/App.tsx`
- `web/src/pages/DashboardPage.tsx`
- `pyproject.toml`
- `uv.lock`
- `migrations/env.py`
- `desktop/host/main.py`

## نقاط اختلاف الهيكل التي يجب تسويتها

1. المصدر الفعلي يملك `app/modules/retail` بينما main يحتوي مجلدات placeholder لوحدات `pos` و`customers` و`suppliers` و`expenses` وغيرها؛ لا تنشأ نسخ مكررة قبل التأكد من الحاجة.
2. المصدر يملك `app/modules/reports` و`app/modules/reporting`؛ احتفظ بالمسارين كما في المصدر إلى أن تراجع imports، ولا تخلط بينهما.
3. المصدر يملك `deploy/windows`، بينما main كان يحتوي أيضًا مسارًا فارغًا `deploy/windows/installer`. لا تنقل المثبت دون فحص مسارات build الفعلية.
4. المصدر يحتوي migrations فعلية 0001–0025؛ main يحتوي مجلد migrations فارغًا تقريبًا. لا تدمج سلسلتين متعارضتين ولا تعِد ترقيم migrations عشوائيًا.
5. المصدر يحتوي واجهة React فعلية؛ main كان يملك مجلدات واجهة فارغة. يجب استيرادها كحزمة متماسكة مع package manifests والاختبارات.
6. المصدر الحالي يعتمد مكونات PostgreSQL في أجزاء من ORM وmigrations وruntime. لا يكفي تغيير مجلد قاعدة البيانات أو إضافة SQLite engine لاعتبار التطبيق متوافقًا مع SQLite.

## ترتيب الاستيراد الصحيح

1. تثبيت ملفات الجذر أولًا: `pyproject.toml`, `uv.lock`, `README*`, `.python-version`, `alembic.ini`.
2. استيراد `app/shared` و`app/config.py` و`app/main.py` ثم جميع modules وAPI routes كما هي، قبل أي تحويل داخلي.
3. استيراد سلسلة migrations كاملة وملفات scripts وtests.
4. استيراد `web` بالكامل مع `package.json` وlockfile.
5. استيراد `desktop` و`deploy` مع الحفاظ على الروابط بين build scripts والملفات الفعلية.
6. إزالة placeholders غير المستخدمة فقط بعد نجاح مقارنة المسارات.
7. بعد اكتمال المطابقة، تنفيذ تحويل PostgreSQL إلى SQLite في تغييرات محددة مع اختبارات محاسبية وعزل ونسخ احتياطي واستعادة وبناء Windows.

## حالة هذا التغيير

هذا الفرع يصحح خريطة الهيكل ويوثق الفجوة حتى لا يختلط الهيكل التمهيدي بالمصدر الفعلي. لا يدّعي استيراد 283 ملفًا أو اكتمال التطبيق. لا ينبغي دمجه باعتباره استيرادًا كاملًا للمشروع؛ دمجه يثبت مرجعًا تنظيميًا واضحًا فقط.
