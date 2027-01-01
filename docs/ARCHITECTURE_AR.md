# البنية المستهدفة

```text
Tauri Desktop Shell
  ├─ React UI (Arabic RTL, feature modules)
  └─ Rust application services
       ├─ Authentication / RBAC
       ├─ Sales & POS
       ├─ Purchases
       ├─ Inventory
       ├─ Parties (customers/suppliers)
       ├─ Finance & Cash
       ├─ General Ledger (new foundation)
       ├─ Reports
       ├─ Printing / PDF
       └─ Backup / Restore
              └─ SQLite (single local database, WAL)
```

## قواعد لا تتغير
- كل المبالغ أعداد صحيحة بوحدة الألف من القرش، لا `float`.
- كل مستند مالي يُحفظ داخل transaction واحدة.
- لا يسمح بترحيل قيد غير متوازن؛ مجموع المدين = مجموع الدائن.
- القيود المرحلة غير قابلة للتعديل أو الحذف؛ التصحيح بقيد عكسي.
- تحديثات المخزون والرصيد والقيد المحاسبي يجب أن تكون ذرية ضمن transaction واحدة.
- قاعدة البيانات والنسخ الاحتياطية في مجلد بيانات المستخدم، لا داخل Program Files.
- لا اتصال خارجي مطلوب لفتح البرنامج أو تسجيل البيع أو قراءة التقارير.
- لا تزامن شبكي متعدد الأجهزة في الإصدار المحلي الأول.

## ملاحظات تقنية
قاعدة Safqah تستخدم SQLx migrations تلقائيًا، لذلك أُضيفت هجرة 0002. الجداول لا تعني أن كل شاشات GL أو الترحيل المحاسبي متاحة بعد. يجب بناء command/service layer واختبارات التوازن والإقفال قبل تشغيلها في نشاط فعلي.
