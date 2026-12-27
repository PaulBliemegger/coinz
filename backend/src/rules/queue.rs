use super::{Operator, Snapshot, history_suggestions::meaningful, snapshot, suggest};
use crate::error::Result;
use serde::Serialize;
use sqlx::{FromRow, SqliteConnection};
use std::collections::{BTreeSet, HashMap};

#[derive(FromRow)]
struct Purchase {
    id: String,
    description: String,
    source_id: Option<String>,
    category_id: Option<String>,
    archived: bool,
}

async fn purchases(conn: &mut SqliteConnection, owner: &str) -> Result<Vec<Purchase>> {
    Ok(sqlx::query_as(
        "SELECT t.id,t.description,t.source_id,c.category_id,COALESCE(k.archived,0) AS archived
 FROM ledger_activity t
 LEFT JOIN entry_categories c ON c.user_id=t.user_id AND c.transaction_id=t.id
 LEFT JOIN classifications k ON k.user_id=t.user_id AND k.id=c.category_id
 WHERE t.user_id=? AND t.purchase_id IS NULL AND NOT t.is_transfer",
    )
    .bind(owner)
    .fetch_all(conn)
    .await?)
}

#[derive(Default)]
struct History {
    categories: BTreeSet<String>,
    count: usize,
    archived: bool,
}

pub struct Evidence {
    rules: Snapshot,
    history: HashMap<(Option<String>, String), History>,
    pub(crate) frequency: HashMap<String, usize>,
}

#[derive(Serialize)]
pub struct Advice {
    pub(crate) category_id: Option<String>,
    rules: Vec<String>,
    support: usize,
    pub(crate) conflict: bool,
}

fn useful(text: &str) -> bool {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(meaningful)
}

impl Evidence {
    pub async fn read(conn: &mut SqliteConnection, owner: &str) -> Result<Self> {
        let rules = snapshot(conn, owner).await?;
        let mut history = HashMap::<_, History>::new();
        let mut frequency = HashMap::new();
        for row in purchases(conn, owner).await? {
            if let Some(id) = row.category_id {
                if !row.archived {
                    *frequency.entry(id.clone()).or_default() += 1;
                }
                let item = history
                    .entry((row.source_id, row.description.to_lowercase()))
                    .or_default();
                item.categories.insert(id);
                item.count += 1;
                item.archived |= row.archived;
            }
        }
        Ok(Self {
            rules,
            history,
            frequency,
        })
    }
    pub fn advice(&self, text: &str, source: &Option<String>) -> Advice {
        let suggestion = suggest(&self.rules, text, source.as_deref());
        let rules = suggestion
            .matched_rules
            .into_iter()
            .filter(|r| r.category_id.is_some())
            .map(|r| r.name)
            .collect();
        let mut candidates: BTreeSet<_> = suggestion.category_candidates.into_iter().collect();
        let mut support = 0;
        let mut archived = false;
        if let Some(item) = self.history.get(&(source.clone(), text.to_lowercase())) {
            candidates.extend(item.categories.iter().cloned());
            support = item.count;
            archived = item.archived;
        }
        let conflict = archived || candidates.len() > 1;
        let category_id =
            if !conflict && ((support >= 2 && useful(text)) || suggestion.category_id.is_some()) {
                candidates.pop_first()
            } else {
                None
            };
        Advice {
            category_id,
            rules,
            support,
            conflict,
        }
    }
}

#[derive(Serialize)]
pub struct Draft {
    description: String,
    operator: Operator,
    source_id: Option<String>,
    category_id: String,
    support: usize,
}

// Check the whole proposed scope, including entries outside the reviewed page.
// A source-free rule applies across sources in the existing rule editor.
pub async fn draft(
    conn: &mut SqliteConnection,
    owner: &str,
    ids: &[String],
    phrase: Option<&str>,
) -> Result<Option<Draft>> {
    let rows = purchases(conn, owner).await?;
    let selected: Vec<_> = rows.iter().filter(|r| ids.contains(&r.id)).collect();
    let Some(first) = selected.first() else {
        return Ok(None);
    };
    let Some(category) = &first.category_id else {
        return Ok(None);
    };
    if selected.len() != ids.len() || selected.iter().any(|r| r.source_id != first.source_id) {
        return Ok(None);
    }
    let (operator, text) = if selected
        .iter()
        .all(|r| Operator::Equals.matches(&first.description, &r.description))
    {
        (Operator::Equals, first.description.as_str())
    } else if let Some(shared) = phrase.filter(|p| {
        selected
            .iter()
            .all(|r| Operator::Contains.matches(p, &r.description))
    }) {
        (Operator::Contains, shared)
    } else {
        return Ok(None);
    };
    if !useful(text) || text.chars().count() > 200 {
        return Ok(None);
    }
    let rules = snapshot(conn, owner).await?;
    let mut support = 0;
    for row in &rows {
        if first.source_id.is_some() && row.source_id != first.source_id
            || !operator.matches(text, &row.description)
        {
            continue;
        }
        if row.archived
            || row.category_id.as_ref().is_some_and(|id| id != category)
            || rules.rules.iter().any(|rule| {
                rule.enabled
                    && rule.category_id.is_some()
                    && rule.matches(&row.description, row.source_id.as_deref())
            })
        {
            return Ok(None);
        }
        if row.category_id.is_some() && row.source_id == first.source_id {
            support += 1
        }
    }
    Ok((support >= 2).then(|| Draft {
        description: text.to_owned(),
        operator,
        source_id: first.source_id.clone(),
        category_id: category.clone(),
        support,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generic_history_can_block_but_not_suggest() {
        let mut evidence = Evidence {
            rules: Snapshot {
                revision: 0,
                rules: vec![],
            },
            history: HashMap::new(),
            frequency: HashMap::new(),
        };
        let key = (None, "card payment".to_owned());
        evidence.history.insert(
            key.clone(),
            History {
                categories: BTreeSet::from(["food".into()]),
                count: 3,
                archived: false,
            },
        );
        assert!(evidence.advice("CARD PAYMENT", &None).category_id.is_none());
        evidence
            .history
            .get_mut(&key)
            .unwrap()
            .categories
            .insert("travel".into());
        assert!(evidence.advice("CARD PAYMENT", &None).conflict);
    }
}
