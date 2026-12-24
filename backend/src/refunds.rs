use crate::error::{AppError, Result};
use sqlx::SqliteConnection;
use std::collections::HashMap;

pub async fn set(
    conn: &mut SqliteConnection,
    owner: &str,
    id: &str,
    purchase: Option<&str>,
) -> Result<()> {
    let current: Option<String> = sqlx::query_scalar(
        "SELECT purchase_id FROM refund_links WHERE user_id=? AND transaction_id=?",
    )
    .bind(owner)
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    if current.as_deref() == purchase {
        return Ok(());
    }
    sqlx::query("DELETE FROM refund_links WHERE user_id=? AND transaction_id=?")
        .bind(owner)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    if let Some(purchase) = purchase {
        if id == purchase {
            return Err(AppError::invalid("Choose a separate purchase."));
        }
        let result=sqlx::query("INSERT INTO refund_links(user_id,transaction_id,purchase_id) SELECT user_id,?,id FROM transactions WHERE user_id=? AND id=?").bind(id).bind(owner).bind(purchase).execute(conn).await?;
        if result.rows_affected() != 1 {
            return Err(AppError::not_found());
        }
    }
    Ok(())
}

// Check the final state of a grouped edit. A link can be affected by edits
// to either leg, or by replacing all relationships during account recovery.
pub async fn validate(conn: &mut SqliteConnection, owner: &str) -> Result<()> {
    let rows:Vec<(String,i64,i64,bool)>=sqlx::query_as(
        "SELECT p.id,p.amount_cents,r.amount_cents,
         r.date>=p.date AND NOT r.is_transfer AND NOT p.is_transfer AND receipt.transaction_id IS NULL
         FROM refund_links l JOIN transactions p ON p.user_id=l.user_id AND p.id=l.purchase_id
         JOIN transactions r ON r.user_id=l.user_id AND r.id=l.transaction_id
         LEFT JOIN income_receipts receipt ON receipt.user_id=l.user_id AND receipt.transaction_id=r.id
         WHERE l.user_id=?").bind(owner).fetch_all(conn).await?;
    let mut totals = HashMap::new();
    for (purchase, amount, refund, valid) in rows {
        if !valid || amount >= 0 || refund <= 0 {
            return Err(AppError::invalid(
                "Link a positive refund to an expense on or before its date. Unlink transfers or expected income first.",
            ));
        }
        let total = totals.entry(purchase).or_insert(0i128);
        *total += i128::from(refund);
        if *total > -i128::from(amount) {
            return Err(AppError::invalid(
                "Total refunds cannot exceed the purchase. Reduce or unlink a refund first.",
            ));
        }
    }
    Ok(())
}

pub async fn ensure_deletable(conn: &mut SqliteConnection, owner: &str, id: &str) -> Result<()> {
    if sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM refund_links WHERE user_id=?1 AND (transaction_id=?2 OR purchase_id=?2))").bind(owner).bind(id).fetch_one(conn).await?{
        return Err(AppError::invalid("Unlink the refund before deleting either entry."));
    }
    Ok(())
}
