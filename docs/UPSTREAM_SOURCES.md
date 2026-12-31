# Upstream sources and licence register

## Primary source
- Project: Al-Mahmoud Accounting ERP
- Repository: https://github.com/alshahia/accounting_app
- Licence: MIT (LICENSE was present in the supplied source archive)
- Use: existing accounting/business logic foundation for Wizan
- Required: retain original copyright and MIT notice; record derived files and changes.

## Reviewed references
- KARZOUN ERP — https://github.com/mkarson1997/KARZOUN_ERP — MIT, LICENSE verified. Reference for Windows desktop, SQLite, MVVM/service boundaries, backup/restore and RTL.
- Nuzum Open Source ERP — https://github.com/ahmedmostafa27102002-arch/nuzum-open-source-erp — MIT, LICENSE verified. Functional reference for ERP modules and workflows; PostgreSQL stack is not adopted.
- Safqah — https://github.com/a7medalyapany/safqah — no LICENSE found at repository root during review. Do not copy or redistribute source code unless explicit permission/licence is obtained.
- accounting-bg — https://github.com/BGHUSSEINSASH/accounting-bg — no LICENSE found at repository root during review. Do not copy or redistribute source code unless explicit permission/licence is obtained.
- ERPNext — https://github.com/frappe/erpnext — GPL-3.0. No code is being imported in this implementation.

## Rule
A public repository is not automatically permissively licensed. Missing LICENSE is not permission. Keep source attribution and notices for every copied/derived component and re-check each dependency's licence before release.
