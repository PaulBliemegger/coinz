use super::{
    Operator, Rule, Snapshot,
    history::{Example, RecordedEntry, recorded_entries},
    snapshot,
};
use crate::{
    AppState, auth,
    error::{AppError, Result},
};
use axum::{Json, extract::State};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap, HashSet};
use tower_sessions::Session;

const GROUP_LIMIT: usize = 6;
const CANDIDATE_LIMIT: usize = 32;

#[derive(Serialize)]
struct RuleLink {
    id: String,
    name: String,
}

impl From<&Rule> for RuleLink {
    fn from(rule: &Rule) -> Self {
        Self {
            id: rule.id.clone(),
            name: rule.name.clone(),
        }
    }
}

#[derive(Serialize)]
pub struct HistorySuggestion {
    pattern: String,
    operator: Operator,
    source_id: Option<String>,
    uncategorized_count: usize,
    match_count: usize,
    examples: Vec<Example>,
    category_id: Option<String>,
    covered_by: Option<RuleLink>,
    conflicting_rules: Vec<RuleLink>,
}

pub async fn list(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<Vec<HistorySuggestion>>> {
    let user = auth::user(&session, &state.pool).await?;
    let mut tx = state.pool.begin().await?;
    let entries = recorded_entries(&mut tx, &user.id, None, false).await?;
    let rules = snapshot(&mut tx, &user.id).await?;
    tx.commit().await?;
    let suggestions = tokio::task::spawn_blocking(move || build(&entries, &rules))
        .await
        .map_err(AppError::internal)?;
    Ok(Json(suggestions))
}

pub(super) fn meaningful(word: &str) -> bool {
    word.chars().filter(|ch| ch.is_alphabetic()).count() >= 2
        && !matches!(
            word,
            "card"
                | "credit"
                | "debit"
                | "eur"
                | "payment"
                | "pos"
                | "purchase"
                | "sepa"
                | "transaction"
                | "transfer"
                | "visa"
        )
}

fn word_spans(description: &str) -> Vec<(usize, usize)> {
    let mut words = Vec::new();
    let mut start = None;
    for (index, ch) in description.char_indices() {
        if ch.is_alphanumeric() {
            start.get_or_insert(index);
        } else if let Some(begin) = start.take() {
            words.push((begin, index));
        }
    }
    if let Some(begin) = start {
        words.push((begin, description.len()));
    }
    words
}

struct Candidate<'a> {
    operator: Operator,
    pattern: &'a str,
    count: usize,
}

fn candidates<'a>(entries: &[RecordedEntry], descriptions: &'a [String]) -> Vec<Candidate<'a>> {
    let mut exact: HashMap<&str, usize> = HashMap::new();
    for (entry, description) in entries.iter().zip(descriptions) {
        if entry.category_id.is_none() {
            *exact.entry(description).or_default() += 1;
        }
    }
    let mut phrases: HashMap<&str, (usize, usize)> = HashMap::new();
    let mut exact_candidates = Vec::new();
    for (description, count) in exact {
        let words = word_spans(description);
        if count >= 2
            && description.trim() == description
            && description.chars().count() <= 200
            && words
                .iter()
                .any(|&(start, end)| meaningful(&description[start..end]))
        {
            exact_candidates.push(Candidate {
                operator: Operator::Equals,
                pattern: description,
                count,
            });
        }
        let mut supported = HashSet::new();
        for size in 2..=4 {
            for phrase in words.windows(size) {
                if phrase
                    .iter()
                    .filter(|&&(start, end)| meaningful(&description[start..end]))
                    .count()
                    < 2
                    || phrase.iter().any(|&(start, end)| {
                        !description[start..end].chars().any(char::is_alphabetic)
                    })
                {
                    continue;
                }
                let pattern = &description[phrase[0].0..phrase[size - 1].1];
                if pattern.chars().count() <= 200 && supported.insert(pattern) {
                    let (support, variants) = phrases.entry(pattern).or_default();
                    *support += count;
                    *variants += 1;
                }
            }
        }
    }
    let mut phrase_candidates: Vec<_> = phrases
        .into_iter()
        .filter(|(_, (_, variants))| *variants >= 2)
        .map(|(pattern, (count, _))| Candidate {
            operator: Operator::Contains,
            pattern,
            count,
        })
        .collect();
    for group in [&mut exact_candidates, &mut phrase_candidates] {
        group.sort_unstable_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| b.pattern.len().cmp(&a.pattern.len()))
                .then_with(|| a.pattern.cmp(b.pattern))
        });
        group.truncate(CANDIDATE_LIMIT);
    }
    exact_candidates.extend(phrase_candidates);
    exact_candidates.sort_by_key(|candidate| std::cmp::Reverse(candidate.count));
    exact_candidates
}

fn build(entries: &[RecordedEntry], rules: &Snapshot) -> Vec<HistorySuggestion> {
    let descriptions: Vec<_> = entries
        .iter()
        .map(|row| row.example.description.to_lowercase())
        .collect();
    let category_rules: Vec<_> = rules
        .rules
        .iter()
        .filter(|rule| rule.enabled && rule.category_id.is_some())
        .collect();
    let mut already_shown = HashSet::new();
    let mut suggestions = Vec::new();
    for candidate in candidates(entries, &descriptions) {
        let matches: Vec<_> = entries
            .iter()
            .zip(&descriptions)
            .filter_map(|(entry, description)| {
                candidate
                    .operator
                    .matches_lowercase(candidate.pattern, description)
                    .then_some(entry)
            })
            .collect();
        let uncategorized: Vec<_> = matches
            .iter()
            .copied()
            .filter(|entry| entry.category_id.is_none())
            .collect();
        if uncategorized
            .iter()
            .all(|entry| already_shown.contains(&entry.example.id))
        {
            continue;
        }
        already_shown.extend(uncategorized.iter().map(|entry| &entry.example.id));
        suggestions.push(suggestion(
            candidate,
            &matches,
            &uncategorized,
            &category_rules,
        ));
        if suggestions.len() == GROUP_LIMIT {
            break;
        }
    }
    suggestions
}

fn suggestion(
    candidate: Candidate<'_>,
    matches: &[&RecordedEntry],
    uncategorized: &[&RecordedEntry],
    category_rules: &[&Rule],
) -> HistorySuggestion {
    let mut covered_by = None;
    let mut matched_rules = Vec::new();
    let mut proposed_categories = BTreeSet::new();
    for &rule in category_rules {
        let count = uncategorized
            .iter()
            .filter(|entry| rule.matches(&entry.example.description, entry.source_id.as_deref()))
            .count();
        if count != 0 {
            matched_rules.push(rule);
            proposed_categories.extend(rule.category_id.as_deref());
            if count == uncategorized.len() && covered_by.is_none() {
                covered_by = Some(rule.into());
            }
        }
    }

    let previous_categories: BTreeSet<_> = matches
        .iter()
        .filter_map(|entry| entry.category_id.as_deref())
        .collect();
    let previous_category = previous_categories.first().copied().filter(|id| {
        previous_categories.len() == 1
            && !matches.iter().any(|entry| entry.category_archived)
            && proposed_categories.iter().all(|proposal| *proposal == *id)
    });
    let conflicting_rules = if proposed_categories.len() > 1 {
        covered_by = None;
        matched_rules.into_iter().map(RuleLink::from).collect()
    } else {
        Vec::new()
    };
    HistorySuggestion {
        pattern: candidate.pattern.to_owned(),
        operator: candidate.operator,
        source_id: None,
        uncategorized_count: uncategorized.len(),
        match_count: matches.len(),
        examples: uncategorized
            .iter()
            .take(3)
            .map(|row| row.example.clone())
            .collect(),
        category_id: previous_category.map(str::to_owned),
        covered_by,
        conflicting_rules,
    }
}
