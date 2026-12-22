use super::Candidate;
use crate::rules::{Operator, Suggestions};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const EXAMPLE_LIMIT: usize = 3;

#[derive(Serialize)]
pub(super) struct RuleDraft {
    description: String,
    operator: Operator,
    source_id: Option<String>,
    category_id: Option<String>,
    label_ids: Vec<String>,
    entry_count: usize,
    examples: Vec<Candidate>,
}

pub(super) struct AddedEntry<'a> {
    pub(super) example: Candidate,
    pub(super) category_id: Option<String>,
    pub(super) label_ids: Vec<String>,
    pub(super) rule_pattern: Option<&'a str>,
    pub(super) suggestions: Suggestions,
}

pub(super) fn build(entries: &[AddedEntry<'_>], source_id: Option<&str>) -> Vec<RuleDraft> {
    let patterns: BTreeSet<_> = entries
        .iter()
        .filter_map(|entry| entry.rule_pattern)
        .collect();
    let mut drafts: Vec<_> = patterns
        .into_iter()
        .filter_map(|pattern| contains_draft(entries, source_id, pattern))
        .collect();

    let mut exact_groups = BTreeMap::<_, Vec<_>>::new();
    for entry in entries {
        exact_groups
            .entry(entry.example.description.to_lowercase())
            .or_default()
            .push(entry);
    }
    let exact_drafts: Vec<_> = exact_groups
        .into_values()
        .filter_map(|group| {
            let first = group[0];
            let labels: BTreeSet<_> = first.label_ids.iter().collect();
            if group.iter().any(|entry| {
                entry.category_id != first.category_id
                    || entry.label_ids.iter().collect::<BTreeSet<_>>() != labels
            }) {
                return None;
            }
            if labels.is_empty()
                && drafts.iter().any(|draft| {
                    draft.category_id == first.category_id
                        && Operator::Contains
                            .matches(&draft.description, &first.example.description)
                })
            {
                return None;
            }
            draft(
                Operator::Equals,
                &first.example.description,
                source_id,
                first.category_id.as_deref(),
                labels.into_iter().cloned().collect(),
                &group,
            )
        })
        .collect();
    drafts.extend(exact_drafts);
    drafts
}

fn contains_draft(
    entries: &[AddedEntry<'_>],
    source_id: Option<&str>,
    pattern: &str,
) -> Option<RuleDraft> {
    let group: Vec<_> = entries
        .iter()
        .filter(|entry| Operator::Contains.matches(pattern, &entry.example.description))
        .collect();
    let first = group
        .iter()
        .find(|entry| entry.rule_pattern == Some(pattern))?;
    let category = first.category_id.as_deref()?;
    // Require two distinct descriptions explicitly classified together. Other
    // additions the literal would match must agree with the resulting category.
    if !group.iter().any(|entry| {
        entry.rule_pattern == Some(pattern)
            && !Operator::Equals.matches(&first.example.description, &entry.example.description)
    }) || group
        .iter()
        .any(|entry| entry.category_id.as_deref() != Some(category))
    {
        return None;
    }
    draft(
        Operator::Contains,
        pattern,
        source_id,
        Some(category),
        Vec::new(),
        &group,
    )
}

fn draft(
    operator: Operator,
    description: &str,
    source_id: Option<&str>,
    category_id: Option<&str>,
    label_ids: Vec<String>,
    group: &[&AddedEntry<'_>],
) -> Option<RuleDraft> {
    if group.len() < 2 || (category_id.is_none() && label_ids.is_empty()) {
        return None;
    }
    let conflicts = group.iter().any(|entry| {
        category_id.is_some_and(|id| {
            entry.suggestions.conflict
                || entry
                    .suggestions
                    .category_id
                    .as_deref()
                    .is_some_and(|existing| existing != id)
        })
    });
    let covered = group.iter().all(|entry| {
        category_id.is_none_or(|id| entry.suggestions.category_id.as_deref() == Some(id))
            && label_ids
                .iter()
                .all(|id| entry.suggestions.label_ids.contains(id))
    });
    if conflicts || covered {
        return None;
    }
    Some(RuleDraft {
        description: description.to_owned(),
        operator,
        source_id: source_id.map(str::to_owned),
        category_id: category_id.map(str::to_owned),
        label_ids,
        entry_count: group.len(),
        examples: group
            .iter()
            .take(EXAMPLE_LIMIT)
            .map(|entry| entry.example.clone())
            .collect(),
    })
}
