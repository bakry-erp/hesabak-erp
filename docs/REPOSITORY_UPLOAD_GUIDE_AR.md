# دليل رفع مشروع حسابك ERP إلى GitHub

المستودع المستهدف: https://github.com/bakry-erp/hesabak-erp

1. فك ضغط `Hesabak-ERP-Project-Structure.zip` في مجلد محلي جديد.
2. افتح المجلد الذي يحتوي مباشرة على `README.md` و`package.json` و`src/` و`src-tauri/`.
3. في GitHub افتح المستودع ثم `Add file` ثم `Upload files`.
4. ارفع **محتويات** المجلد مع الحفاظ على المسارات، وليس ملف ZIP نفسه ولا المجلد الخارجي.
5. راجع الملفات قبل التأكيد، خصوصًا عدم رفع `.env` أو بيانات محلية أو قواعد بيانات فعلية أو مجلدات build/cache.
6. استخدم رسالة commit: `Add Hesabak ERP project structure`.
7. بعد الرفع، تحقق من ظهور `src/`, `src-tauri/`, `docs/`, `scripts/`, `.github/` في الفرع `main`.

ملاحظة: هذا الدليل لا ينفذ الرفع نيابة عنك. لا ترفع أسرارًا أو بيانات عملاء حقيقية.
