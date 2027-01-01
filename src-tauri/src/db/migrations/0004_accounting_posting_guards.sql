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
