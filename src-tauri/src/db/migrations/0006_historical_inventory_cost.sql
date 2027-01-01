-- Preserve inventory cost at the time of each sale.
ALTER TABLE items
ADD COLUMN average_cost_millieme INTEGER NOT NULL DEFAULT 0 CHECK(average_cost_millieme >= 0);

UPDATE items
SET average_cost_millieme=buy_price_millieme
WHERE average_cost_millieme=0 AND buy_price_millieme>0;

CREATE TRIGGER IF NOT EXISTS trg_items_initial_average_cost
AFTER INSERT ON items
WHEN NEW.average_cost_millieme=0 AND NEW.buy_price_millieme>0
BEGIN
  UPDATE items SET average_cost_millieme=NEW.buy_price_millieme WHERE id=NEW.id;
END;

ALTER TABLE invoice_items
ADD COLUMN unit_cost_millieme INTEGER NOT NULL DEFAULT 0 CHECK(unit_cost_millieme >= 0);

UPDATE invoice_items
SET unit_cost_millieme=COALESCE(
  (SELECT CASE WHEN i.average_cost_millieme>0 THEN i.average_cost_millieme ELSE i.buy_price_millieme END
   FROM items i WHERE i.id=invoice_items.item_id),0
)
WHERE unit_cost_millieme=0;

-- A clearing control account keeps card / unspecified split tenders out of cash.
INSERT OR IGNORE INTO chart_of_accounts(code,name_ar,account_type,is_control)
VALUES('1220','متحصلات إلكترونية قيد التسوية','asset',1);
UPDATE chart_of_accounts
SET parent_id=(SELECT id FROM chart_of_accounts WHERE code='1200')
WHERE code='1220';

ALTER TABLE return_items
ADD COLUMN unit_cost_millieme INTEGER NOT NULL DEFAULT 0 CHECK(unit_cost_millieme >= 0);

UPDATE return_items
SET unit_cost_millieme=COALESCE(
  (SELECT ii.unit_cost_millieme FROM invoice_items ii WHERE ii.id=return_items.invoice_item_id),0
)
WHERE unit_cost_millieme=0;

INSERT OR IGNORE INTO chart_of_accounts(code,name_ar,account_type,is_control)
VALUES('2300','أرصدة دائنة للعملاء','liability',1);
UPDATE chart_of_accounts
SET parent_id=(SELECT id FROM chart_of_accounts WHERE code='2000')
WHERE code='2300';

INSERT OR IGNORE INTO chart_of_accounts(code,name_ar,account_type,is_control) VALUES
 ('1500','دفعات مقدمة للموردين','asset',1),
 ('6400','مصروفات تشغيلية عامة','expense',1);
UPDATE chart_of_accounts SET parent_id=(SELECT id FROM chart_of_accounts WHERE code='1000') WHERE code='1500';
UPDATE chart_of_accounts SET parent_id=(SELECT id FROM chart_of_accounts WHERE code='6000') WHERE code='6400';

-- Sales returns and discounts are contra-revenue, not operating expense.
UPDATE chart_of_accounts SET account_type='revenue' WHERE code='4200';

INSERT OR IGNORE INTO chart_of_accounts(code,name_ar,account_type,is_control)
VALUES('2400','التزامات مشتريات غير مسندة','liability',0);
UPDATE chart_of_accounts SET parent_id=(SELECT id FROM chart_of_accounts WHERE code='2000')
WHERE code='2400';
