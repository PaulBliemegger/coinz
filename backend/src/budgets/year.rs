use serde::Serialize;
use sqlx::SqliteConnection;
use std::collections::{BTreeMap, HashSet};

use crate::{
    domain,
    error::{AppError, Result},
};

#[derive(Default)]
struct MonthTotals {
    has_plan: bool,
    target: Option<i128>,
    targeted_spending: i128,
    outside_spending: i128,
}

#[derive(Serialize)]
pub struct BudgetMonth {
    month: String,
    has_plan: bool,
    target_cents: Option<String>,
    targeted_spending_cents: Option<String>,
    remaining_cents: Option<String>,
    outside_spending_cents: String,
}

pub async fn load(
    conn: &mut SqliteConnection,
    owner: &str,
    year: &str,
) -> Result<Vec<BudgetMonth>> {
    let (start, _) = domain::month_range(&format!("{year}-01"))?;
    let (_, end) = domain::month_range(&format!("{year}-12"))?;
    let first = format!("{year}-01");
    let last = format!("{year}-12");
    let mut months: BTreeMap<_, MonthTotals> = (1..=12)
        .map(|number| (format!("{year}-{number:02}"), MonthTotals::default()))
        .collect();
    let plans: Vec<String> = sqlx::query_scalar(
        "SELECT month FROM budget_months WHERE user_id = ? AND month BETWEEN ? AND ?",
    )
    .bind(owner)
    .bind(&first)
    .bind(&last)
    .fetch_all(&mut *conn)
    .await?;
    for month in plans {
        months
            .get_mut(&month)
            .ok_or_else(|| AppError::internal("Invalid stored budget month"))?
            .has_plan = true;
    }

    let targets: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT month, category_id, amount_cents FROM category_budgets
         WHERE user_id = ? AND month BETWEEN ? AND ?",
    )
    .bind(owner)
    .bind(&first)
    .bind(&last)
    .fetch_all(&mut *conn)
    .await?;
    let mut targeted_categories = HashSet::new();
    for (month, category, amount) in &targets {
        let totals = months
            .get_mut(month)
            .ok_or_else(|| AppError::internal("Invalid stored budget month"))?;
        *totals.target.get_or_insert(0) += i128::from(*amount);
        targeted_categories.insert((month.as_str(), category.as_str()));
    }

    let expenses: Vec<(String, Option<String>, i64)> = sqlx::query_as(
        "SELECT substr(t.date, 1, 7), ec.category_id, t.amount_cents
         FROM reportable_transactions t LEFT JOIN entry_categories ec
         ON ec.user_id = t.user_id AND ec.transaction_id = t.category_entry_id
         WHERE t.user_id = ? AND t.date >= ? AND t.date < ? AND t.is_spending",
    )
    .bind(owner)
    .bind(start)
    .bind(end)
    .fetch_all(conn)
    .await?;
    for (month, category, amount) in expenses {
        let totals = months
            .get_mut(&month)
            .ok_or_else(|| AppError::internal("Invalid stored budget month"))?;
        let spending = -i128::from(amount);
        if category
            .as_deref()
            .is_some_and(|id| targeted_categories.contains(&(month.as_str(), id)))
        {
            totals.targeted_spending += spending;
        } else {
            totals.outside_spending += spending;
        }
    }

    Ok(months
        .into_iter()
        .map(|(month, totals)| BudgetMonth {
            month,
            has_plan: totals.has_plan,
            target_cents: totals.target.map(|amount| amount.to_string()),
            targeted_spending_cents: totals.target.map(|_| totals.targeted_spending.to_string()),
            remaining_cents: totals
                .target
                .map(|amount| (amount - totals.targeted_spending).to_string()),
            outside_spending_cents: totals.outside_spending.to_string(),
        })
        .collect())
}
