-- Keep newly-created items with opening quantity represented in the main warehouse.
-- Reconcile any difference between legacy aggregate stock and the sum of warehouse rows.
INSERT INTO warehouse_stock(warehouse_id,item_id,quantity,updated_at)
SELECT (SELECT id FROM warehouses WHERE is_main=1 LIMIT 1),
       i.id,
       i.current_stock - COALESCE(SUM(ws.quantity),0),
       datetime('now')
FROM items i
LEFT JOIN warehouse_stock ws ON ws.item_id=i.id
GROUP BY i.id
HAVING i.current_stock - COALESCE(SUM(ws.quantity),0) <> 0
ON CONFLICT(warehouse_id,item_id)
DO UPDATE SET quantity=warehouse_stock.quantity+excluded.quantity,
              updated_at=datetime('now');

CREATE TRIGGER IF NOT EXISTS trg_new_item_opening_stock
AFTER INSERT ON items
WHEN NEW.current_stock <> 0
BEGIN
  INSERT INTO warehouse_stock(warehouse_id,item_id,quantity,updated_at)
  SELECT id,NEW.id,NEW.current_stock,datetime('now')
  FROM warehouses WHERE is_main=1
  ON CONFLICT(warehouse_id,item_id)
  DO UPDATE SET quantity=warehouse_stock.quantity+excluded.quantity,
                updated_at=datetime('now');
END;
