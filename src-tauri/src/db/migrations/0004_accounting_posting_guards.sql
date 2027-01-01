-- Tighten accounting posting and source idempotency.
-- Posted entries require a valid open fiscal period and must fall inside its dates.
CREATE UNIQUE INDEX IF NOT EXISTS idx_journal_source_once
ON journal_entries(source_type, source_id)
WHERE source_id IS NOT NULL AND source_type <> 'manual';

CREATE UNIQUE INDEX IF NOT EXISTS idx_journal_reversal_once
ON journal_entries(reversal_of)
WHERE reversal_of IS NOT NULL;

DROP TRIGGER IF EXISTS trg_journal_must_balance_before_post;
CREATE TRIGGER trg_journal_must_balance_before_post
BEFORE UPDATE OF status ON journal_entries
WHEN NEW.status = 'posted' AND OLD.status <> 'posted'
BEGIN
  SELECT CASE
    WHEN NEW.period_id IS NULL
      THEN RAISE(ABORT,'journal entry requires a fiscal period')
    WHEN (SELECT COUNT(*) FROM fiscal_periods WHERE id = NEW.period_id) = 0
      THEN RAISE(ABORT,'fiscal period not found')
    WHEN (SELECT status FROM fiscal_periods WHERE id = NEW.period_id) <> 'open'
      THEN RAISE(ABORT,'fiscal period is not open')
    WHEN NEW.entry_date < (SELECT starts_on FROM fiscal_periods WHERE id = NEW.period_id)
      OR NEW.entry_date > (SELECT ends_on FROM fiscal_periods WHERE id = NEW.period_id)
      THEN RAISE(ABORT,'journal date is outside fiscal period')
    WHEN (SELECT COUNT(*) FROM journal_lines WHERE journal_entry_id = NEW.id) < 2
      THEN RAISE(ABORT,'journal entry requires at least two lines')
    WHEN (SELECT COALESCE(SUM(debit_millieme),0) FROM journal_lines WHERE journal_entry_id = NEW.id) <= 0
      THEN RAISE(ABORT,'journal entry amount must be positive')
    WHEN (SELECT COALESCE(SUM(debit_millieme),0) FROM journal_lines WHERE journal_entry_id = NEW.id)
       <> (SELECT COALESCE(SUM(credit_millieme),0) FROM journal_lines WHERE journal_entry_id = NEW.id)
      THEN RAISE(ABORT,'journal entry is not balanced')
  END;
END;

-- A useful Egyptian small-business chart of accounts is available on first launch.
-- Detail accounts are separated from grouping accounts so reports can aggregate safely.
INSERT OR IGNORE INTO chart_of_accounts(code,name_ar,account_type,is_control) VALUES
 ('1000','الأصول','asset',0),
 ('1100','النقدية بالصندوق','asset',0),
 ('1110','الخزينة الرئيسية','asset',1),
 ('1200','البنوك','asset',0),
 ('1210','الحساب البنكي الرئيسي','asset',1),
 ('1300','المخزون','asset',1),
 ('1400','العملاء','asset',1),
 ('2000','الخصوم','liability',0),
 ('2100','الموردون','liability',1),
 ('2200','ضريبة القيمة المضافة المستحقة','liability',1),
 ('3000','حقوق الملكية','equity',0),
 ('3100','رأس المال','equity',0),
 ('4000','الإيرادات','revenue',0),
 ('4100','إيرادات المبيعات','revenue',0),
 ('4200','مردودات وخصومات المبيعات','expense',0),
 ('5000','تكلفة البضاعة المباعة','expense',0),
 ('6000','المصروفات التشغيلية','expense',0),
 ('6100','الإيجارات','expense',0),
 ('6200','الأجور والرواتب','expense',0),
 ('6300','المرافق والصيانة','expense',0);

UPDATE chart_of_accounts SET parent_id=(SELECT id FROM chart_of_accounts WHERE code='1000')
 WHERE code IN ('1100','1200','1300','1400');
UPDATE chart_of_accounts SET parent_id=(SELECT id FROM chart_of_accounts WHERE code='1100')
 WHERE code='1110';
UPDATE chart_of_accounts SET parent_id=(SELECT id FROM chart_of_accounts WHERE code='1200')
 WHERE code='1210';
UPDATE chart_of_accounts SET parent_id=(SELECT id FROM chart_of_accounts WHERE code='2000')
 WHERE code IN ('2100','2200');
UPDATE chart_of_accounts SET parent_id=(SELECT id FROM chart_of_accounts WHERE code='3000')
 WHERE code='3100';
UPDATE chart_of_accounts SET parent_id=(SELECT id FROM chart_of_accounts WHERE code='4000')
 WHERE code IN ('4100','4200');
UPDATE chart_of_accounts SET parent_id=(SELECT id FROM chart_of_accounts WHERE code='6000')
 WHERE code IN ('6100','6200','6300');
