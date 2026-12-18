CREATE TABLE refund_links (
    user_id TEXT NOT NULL,
    transaction_id TEXT PRIMARY KEY NOT NULL,
    purchase_id TEXT NOT NULL CHECK(purchase_id<>transaction_id),
    FOREIGN KEY(transaction_id,user_id) REFERENCES transactions(id,user_id),
    FOREIGN KEY(purchase_id,user_id) REFERENCES transactions(id,user_id)
);
CREATE INDEX purchase_refunds ON refund_links(user_id,purchase_id);

CREATE TRIGGER linked_refund AFTER INSERT ON refund_links BEGIN
    UPDATE transactions SET revision=revision+1 WHERE user_id=NEW.user_id AND id IN (NEW.transaction_id,NEW.purchase_id);
END;
CREATE TRIGGER unlinked_refund AFTER DELETE ON refund_links BEGIN
    UPDATE transactions SET revision=revision+1 WHERE user_id=OLD.user_id AND id IN (OLD.transaction_id,OLD.purchase_id);
END;

CREATE VIEW ledger_activity AS
SELECT t.*,r.purchase_id,COALESCE(r.purchase_id,t.id) AS category_entry_id,
       (t.amount_cents<0 OR r.purchase_id IS NOT NULL) AS is_spending
FROM transactions t LEFT JOIN refund_links r ON r.user_id=t.user_id AND r.transaction_id=t.id;

DROP VIEW reportable_transactions;
CREATE VIEW reportable_transactions AS SELECT * FROM ledger_activity WHERE is_transfer=0;
