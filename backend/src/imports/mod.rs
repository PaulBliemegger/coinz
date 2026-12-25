mod classification;
pub mod history;
mod parse;
pub mod portable;
pub mod profiles;
mod rule_drafts;

use crate::{
    AppState, auth,
    error::{AppError, Result},
};
use axum::{Json, extract::State};
use parse::Row;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, SqliteConnection};
use std::collections::{HashMap, HashSet};
use tower_sessions::Session;
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    source_id: Option<String>,
    profile_id: Option<String>,
    profile_revision: Option<i64>,
    layout: Option<profiles::Layout>,
    #[serde(default)]
    descriptions: HashMap<usize, String>,
    #[serde(default)]
    classifications: HashMap<usize, classification::Draft>,
    rules_revision: Option<i64>,
    csv: String,
    filename: Option<String>,
    #[serde(default)]
    decisions: Vec<Decision>,
    selected_records: Option<Vec<usize>>,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Decision {
    Keep {
        record: usize,
    },
    Skip {
        record: usize,
    },
    Match {
        record: usize,
        transaction_id: String,
    },
}

impl Decision {
    fn record(&self) -> usize {
        match self {
            Self::Keep { record } | Self::Skip { record } | Self::Match { record, .. } => *record,
        }
    }
}

#[derive(Clone, Serialize, FromRow)]
struct Candidate {
    id: String,
    date: String,
    description: String,
    amount_cents: String,
}

#[derive(Serialize)]
struct PreviewRow {
    #[serde(flatten)]
    row: Row,
    #[serde(skip_serializing_if = "Option::is_none")]
    csv_category_id: Option<String>,
    status: &'static str,
    candidates: Vec<Candidate>,
    more_candidates: bool,
    duplicate_reasons: Vec<DuplicateReason>,
    description_error: Option<String>,
    rule_suggestions: crate::rules::Suggestions,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum DuplicateReason {
    SameFileFields { other_record: usize },
    RecordedEntry,
    SameFileId { other_record: usize },
    RecordedIdConflict,
    SameFileEntryReference,
    RecordedEntryReferenceConflict,
    RecordedFileRowConflict,
}

#[derive(Serialize)]
pub struct Preview {
    rules_revision: i64,
    rows: Vec<PreviewRow>,
}

#[derive(FromRow)]
struct Evidence {
    external_id: String,
    date: String,
    description: String,
    amount_cents: i64,
    transaction_id: Option<String>,
}

async fn owned_source(conn: &mut SqliteConnection, user: &str, source: &str) -> Result<()> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM transaction_sources WHERE user_id = ? AND id = ?)",
    )
    .bind(user)
    .bind(source)
    .fetch_one(conn)
    .await?;
    if !exists {
        return Err(AppError::not_found());
    }
    Ok(())
}

async fn classify(
    conn: &mut SqliteConnection,
    user: &str,
    input: &Input,
    hash: &str,
    rows: Vec<Row>,
) -> Result<Preview> {
    if let Some(source) = &input.source_id {
        owned_source(conn, user, source).await?;
    }
    let rules = crate::rules::snapshot(conn, user).await?;
    let mut categories = HashMap::new();
    if rows.iter().any(|row| row.csv_category.is_some()) {
        let active:Vec<(String,String)>=sqlx::query_as("SELECT name_key,id FROM classifications WHERE user_id=? AND kind='category' AND archived=0").bind(user).fetch_all(&mut *conn).await?;
        categories.extend(active);
    }
    // Inspect the whole file so ID-less rows also see stable-ID counterparts later on.
    let fields_with_ids: HashMap<_, _> = rows
        .iter()
        .filter(|row| row.error.is_none() && !row.external_id.is_empty())
        .map(|row| {
            (
                (row.date.clone(), row.description.clone(), row.cents),
                row.record,
            )
        })
        .collect();
    let mut seen_ids = HashMap::new();
    let mut seen_fields = HashMap::new();
    let mut seen_native = HashSet::new();
    let mut result = Vec::new();
    for row in rows {
        let mut status = "new";
        let mut candidates = Vec::new();
        let mut duplicate_reasons = Vec::new();
        let repeated_id = if row.external_id.is_empty() {
            None
        } else {
            seen_ids.insert(row.external_id.clone(), row.record)
        };
        let fields = (row.date.clone(), row.description.clone(), row.cents);
        let matching_identified_record = fields_with_ids.get(&fields).copied();
        let matching_previous_record = seen_fields.insert(fields, row.record);
        let repeated_native = row
            .portable
            .as_ref()
            .is_some_and(|m| !seen_native.insert(m.entry_ref.clone()));
        let native_existing = portable::existing(conn, user, &row).await?;
        let repeated_file = sqlx::query_as::<_, Evidence>("SELECT external_id,date,description,amount_cents,transaction_id FROM import_records WHERE user_id=? AND source_id IS ? AND file_hash=? AND record_number=?")
            .bind(user).bind(&input.source_id).bind(hash).bind(row.record as i64).fetch_optional(&mut *conn).await?;
        if row.error.is_some() {
            status = "invalid";
        } else if repeated_native {
            duplicate_reasons.push(DuplicateReason::SameFileEntryReference);
            status = "conflict";
        } else if let Some((_, same)) = native_existing {
            if !same {
                duplicate_reasons.push(DuplicateReason::RecordedEntryReferenceConflict);
            }
            status = if same { "known" } else { "conflict" };
        } else if let Some(original) = repeated_file {
            status = if original.date == row.date
                && original.description == row.description
                && original.amount_cents == row.cents
                && original.external_id == row.external_id
            {
                "known"
            } else {
                duplicate_reasons.push(DuplicateReason::RecordedFileRowConflict);
                "conflict"
            };
        } else if let Some(other_record) = repeated_id {
            duplicate_reasons.push(DuplicateReason::SameFileId { other_record });
            status = if input.source_id.is_some() {
                "conflict"
            } else {
                "review"
            };
        } else {
            let evidence = if row.external_id.is_empty() || input.source_id.is_none() {
                None
            } else {
                sqlx::query_as::<_, Evidence>("SELECT external_id,date,description,amount_cents,transaction_id FROM import_records WHERE user_id=? AND source_id IS ? AND external_id=? AND disposition='accepted' LIMIT 1")
                    .bind(user).bind(&input.source_id).bind(&row.external_id).fetch_optional(&mut *conn).await?
            };
            if let Some(original) = evidence {
                status = if original.date == row.date
                    && original.description == row.description
                    && original.amount_cents == row.cents
                {
                    "known"
                } else {
                    duplicate_reasons.push(DuplicateReason::RecordedIdConflict);
                    "conflict"
                };
            } else {
                // Different stable IDs are separate purchases. Exact manual matches and
                // ID-less overlaps are suggestions only, including original edited fields.
                candidates = sqlx::query_as::<_, Candidate>(
                    "SELECT t.id,t.date,t.description,CAST(t.amount_cents AS TEXT) AS amount_cents FROM transactions t
                     WHERE t.user_id=? AND (? IS NULL OR t.source_id IS ? OR t.source_id IS NULL OR EXISTS(
                       SELECT 1 FROM import_records r WHERE r.user_id=t.user_id AND r.source_id IS ? AND r.transaction_id=t.id AND r.disposition='accepted'))
                     AND ((t.date=? AND t.description=? AND t.amount_cents=?) OR EXISTS(
                       SELECT 1 FROM import_records r WHERE r.user_id=t.user_id AND r.source_id IS ? AND r.transaction_id=t.id AND r.disposition='accepted' AND r.date=? AND r.description=? AND r.amount_cents=?))
                     AND (?='' OR NOT EXISTS(SELECT 1 FROM import_records r WHERE r.user_id=t.user_id AND r.source_id IS ? AND r.transaction_id=t.id AND r.external_id<>'' AND r.disposition='accepted'))
                     ORDER BY t.id LIMIT 21")
                    .bind(user).bind(&input.source_id).bind(&input.source_id).bind(&input.source_id).bind(&row.date).bind(&row.description).bind(row.cents)
                    .bind(&input.source_id).bind(&row.date).bind(&row.description).bind(row.cents)
                    .bind(if input.source_id.is_none(){""}else{&row.external_id}).bind(&input.source_id).fetch_all(&mut *conn).await?;
                if row.portable.is_none()
                    && row.external_id.is_empty()
                    && let Some(other_record) =
                        matching_previous_record.or(matching_identified_record)
                {
                    duplicate_reasons.push(DuplicateReason::SameFileFields { other_record });
                }
                if !candidates.is_empty() {
                    duplicate_reasons.push(DuplicateReason::RecordedEntry);
                }
                if !duplicate_reasons.is_empty() {
                    status = "review";
                }
            }
        }
        let description_error = crate::domain::text(&row.description, "Description", 200)
            .err()
            .map(|e| e.1);
        let rule_suggestions = if row.portable.is_none() && matches!(status, "new" | "review") {
            crate::rules::suggest(
                &rules,
                input
                    .descriptions
                    .get(&row.record)
                    .unwrap_or(&row.description)
                    .trim(),
                input.source_id.as_deref(),
            )
        } else {
            crate::rules::Suggestions::default()
        };
        let csv_category_id = row
            .csv_category
            .as_ref()
            .and_then(|name| categories.get(&name.to_lowercase()))
            .cloned();
        let more_candidates = candidates.len() > 20;
        candidates.truncate(20);
        result.push(PreviewRow {
            more_candidates,
            csv_category_id,
            rule_suggestions,
            description_error,
            row,
            status,
            candidates,
            duplicate_reasons,
        });
    }
    Ok(Preview {
        rules_revision: rules.revision,
        rows: result,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SampleInput {
    csv: String,
    delimiter: String,
}
pub async fn sample(
    State(state): State<AppState>,
    session: Session,
    Json(input): Json<SampleInput>,
) -> Result<Json<parse::Sample>> {
    auth::user(&session, &state.pool).await?;
    Ok(Json(parse::sample(&input.csv, &input.delimiter)?))
}
async fn interpretation(
    conn: &mut SqliteConnection,
    user: &str,
    input: &Input,
    commit: bool,
) -> Result<Option<profiles::Layout>> {
    if portable::recognizes(&input.csv) {
        if input.source_id.is_some()
            || input.profile_id.is_some()
            || input.layout.is_some()
            || input.profile_revision.is_some()
        {
            return Err(AppError::invalid(
                "Coinz exports restore their own sources and columns; do not select a source or profile.",
            ));
        }
        return Ok(None);
    }
    match (&input.profile_id, &input.layout) {
        (Some(id), None) => Ok(Some(
            profiles::resolve(conn, user, id, input.profile_revision).await?,
        )),
        (None, Some(layout)) if !commit => {
            layout.validate()?;
            Ok(Some(layout.clone()))
        }
        (None, None) if input.profile_revision.is_none() => Ok(None),
        _ => Err(AppError::invalid(
            "Use a saved profile and its preview revision before committing.",
        )),
    }
}
fn interpret(currency: &str, input: &Input, layout: Option<&profiles::Layout>) -> Result<Vec<Row>> {
    if portable::recognizes(&input.csv) {
        return portable::parse(&input.csv, currency);
    }
    match layout {
        Some(layout) => parse::mapped(&input.csv, layout),
        None => parse::parse(&input.csv),
    }
}
pub async fn preview(
    State(state): State<AppState>,
    session: Session,
    headers: axum::http::HeaderMap,
    Json(input): Json<Input>,
) -> Result<Json<Preview>> {
    let user = auth::user(&session, &state.pool).await?;
    let hash = format!("{:x}", Sha256::digest(input.csv.as_bytes()));
    let mut tx = state.pool.begin().await?;
    let currency = crate::currency::check(&mut tx, &user.id, &headers).await?;
    let layout = interpretation(&mut tx, &user.id, &input, false).await?;
    let rows = interpret(&currency, &input, layout.as_ref())?;
    Ok(Json(
        classify(&mut tx, &user.id, &input, &hash, rows).await?,
    ))
}

#[derive(Serialize)]
pub struct Outcome {
    batch_id: String,
    added: usize,
    matched: usize,
    skipped: usize,
    known: usize,
    latest_month: Option<String>,
    excluded: usize,
    income_cents: String,
    spending_cents: String,
    rule_drafts: Vec<rule_drafts::RuleDraft>,
}

pub async fn commit(
    State(state): State<AppState>,
    session: Session,
    headers: axum::http::HeaderMap,
    Json(input): Json<Input>,
) -> Result<Json<Outcome>> {
    let user = auth::user(&session, &state.pool).await?;
    // Resolve and pin the profile under the same lock as duplicate validation and writes.
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    let currency = crate::currency::check(&mut tx, &user.id, &headers).await?;
    let layout = interpretation(&mut tx, &user.id, &input, true).await?;
    let snapshot = layout
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(AppError::internal)?;
    let rows = interpret(&currency, &input, layout.as_ref())?;
    let hash = format!("{:x}", Sha256::digest(input.csv.as_bytes()));
    let mut decisions = HashMap::new();
    for decision in &input.decisions {
        if decisions.insert(decision.record(), decision).is_some()
            || !rows.iter().any(|r| r.record == decision.record())
        {
            return Err(AppError::invalid("Provide one decision per CSV record."));
        }
    }
    let selected = input
        .selected_records
        .as_ref()
        .map(|records| records.iter().copied().collect::<HashSet<_>>());
    if let (Some(records), Some(selected)) = (&input.selected_records, &selected)
        && (records.len() != selected.len()
            || records
                .iter()
                .any(|id| !rows.iter().any(|r| r.record == *id))
            || decisions.keys().any(|id| !selected.contains(id)))
    {
        return Err(AppError::invalid(
            "Select valid CSV record numbers and decide only selected rows.",
        ));
    }
    for (record, description) in &input.descriptions {
        if !rows.iter().any(|r| r.record == *record)
            || selected.as_ref().is_some_and(|ids| !ids.contains(record))
        {
            return Err(AppError::invalid(
                "Provide descriptions only for selected CSV records.",
            ));
        }
        crate::domain::text(description, "Description", 200)?;
    }
    let preview = classify(&mut tx, &user.id, &input, &hash, rows).await?;
    if input
        .rules_revision
        .is_some_and(|revision| revision != preview.rules_revision)
    {
        return Err(AppError::invalid(
            "Labeling rules changed since preview. Review this file again before importing.",
        ));
    }
    classification::validate(&mut tx, &user.id, &input, &preview).await?;
    let batch = Uuid::new_v4().to_string();
    let mut outcome = Outcome {
        batch_id: batch.clone(),
        added: 0,
        matched: 0,
        skipped: 0,
        known: 0,
        latest_month: None,
        excluded: 0,
        income_cents: String::new(),
        spending_cents: String::new(),
        rule_drafts: Vec::new(),
    };
    let filename = history::filename(input.filename.as_deref())?;
    let dates: Vec<_> = preview
        .rows
        .iter()
        .filter(|r| r.row.error.is_none())
        .map(|r| r.row.date.as_str())
        .collect();
    sqlx::query("INSERT INTO import_batches(id,user_id,source_id,filename,start_date,end_date,interpretation) VALUES(?,?,?,?,?,?,?)")
        .bind(&batch).bind(&user.id).bind(&input.source_id).bind(filename).bind(dates.iter().min().copied()).bind(dates.iter().max().copied()).bind(&snapshot).execute(&mut *tx).await?;
    let mut income = Vec::new();
    let mut spending = Vec::new();
    let mut added_entries = Vec::new();
    let mut claimed = HashSet::new();
    for item in preview.rows {
        let row = item.row;
        if selected
            .as_ref()
            .is_some_and(|ids| !ids.contains(&row.record))
            && item.status != "known"
        {
            outcome.excluded += 1;
            continue;
        }
        if item.status == "invalid" {
            return Err(AppError::invalid(format!(
                "Fix CSV record {} before importing.",
                row.record
            )));
        }
        if item.status == "known" {
            // Preserve another file's provenance without changing its linked entry.
            let evidence = if input.source_id.is_some() {
                sqlx::query_as::<_, Evidence>("SELECT external_id,date,description,amount_cents,transaction_id FROM import_records WHERE user_id=? AND source_id IS ? AND external_id=? AND external_id<>'' AND disposition='accepted' LIMIT 1")
                .bind(&user.id).bind(&input.source_id).bind(&row.external_id).fetch_optional(&mut *tx).await?
            } else {
                None
            };
            if let Some(evidence) = evidence {
                record(
                    &mut tx,
                    &user.id,
                    input.source_id.as_deref(),
                    &hash,
                    &row,
                    evidence.transaction_id.as_deref(),
                    "accepted",
                    snapshot.as_deref(),
                )
                .await?;
            }
            let mut known_id: Option<String> = sqlx::query_scalar("SELECT transaction_id FROM import_records WHERE user_id=? AND source_id IS ? AND file_hash=? AND record_number=? AND disposition='accepted'")
                .bind(&user.id).bind(&input.source_id).bind(&hash).bind(row.record as i64).fetch_optional(&mut *tx).await?.flatten();
            if known_id.is_none() && row.portable.is_some() {
                known_id = portable::existing(&mut tx, &user.id, &row)
                    .await?
                    .map(|(id, _)| id);
            }
            if let Some(id) = known_id {
                history::link(&mut tx, &batch, &user.id, &id, "known").await?;
            }
            outcome.known += 1;
            continue;
        }
        let action = decisions.get(&row.record).copied();
        if item.status == "conflict" && !matches!(action, Some(Decision::Skip { .. })) {
            return Err(AppError::invalid(format!(
                "Record {} conflicts with original import evidence or repeats an external ID. Check the mapping or correct the CSV; skip it explicitly to leave it out.",
                row.record
            )));
        }
        if item.status == "review" && action.is_none() {
            return Err(AppError::invalid(format!(
                "Review possible duplicates for record {}.",
                row.record
            )));
        }
        let (id, disposition) = match action {
            Some(Decision::Skip { .. }) => {
                outcome.skipped += 1;
                (None, "skipped")
            }
            Some(Decision::Match { transaction_id, .. }) => {
                if !item.candidates.iter().any(|c| &c.id == transaction_id) {
                    return Err(AppError::invalid(
                        "The selected match is no longer available. Preview again.",
                    ));
                }
                if input.source_id.is_some()
                    && !row.external_id.is_empty()
                    && !claimed.insert(transaction_id)
                {
                    return Err(AppError::invalid(
                        "Two bank IDs cannot match the same entry. Keep a separate purchase or choose another match.",
                    ));
                }
                history::link(&mut tx, &batch, &user.id, transaction_id, "matched").await?;
                if let Some(metadata) = &row.portable {
                    portable::link(&mut tx, &user.id, transaction_id, &metadata.entry_ref).await?;
                }
                outcome.matched += 1;
                (Some(transaction_id.clone()), "accepted")
            }
            Some(Decision::Keep { .. }) | None => {
                let description = crate::domain::text(
                    input
                        .descriptions
                        .get(&row.record)
                        .unwrap_or(&row.description),
                    "Description",
                    200,
                )?;
                let id = Uuid::new_v4().to_string();
                let source = if let Some(metadata) = &row.portable {
                    portable::source(&mut tx, &user.id, metadata).await?
                } else {
                    input.source_id.clone()
                };
                let origin = row.portable.as_ref().map_or("csv", |m| m.origin.as_str());
                let mark_transfer = input
                    .classifications
                    .get(&row.record)
                    .is_some_and(|draft| draft.mark_transfer);
                sqlx::query("INSERT INTO transactions(id,user_id,source_id,date,description,amount_cents,origin,is_transfer) VALUES(?,?,?,?,?,?,?,?)")
                    .bind(&id).bind(&user.id).bind(&source).bind(&row.date).bind(&description).bind(row.cents).bind(origin).bind(mark_transfer).execute(&mut *tx).await?;
                if let Some(metadata) = &row.portable {
                    portable::apply(&mut tx, &user.id, &id, metadata).await?;
                } else {
                    let suggestions = &item.rule_suggestions;
                    let classification = input.classifications.get(&row.record);
                    let (category_id, label_ids) = if row.csv_category.is_some() {
                        let category = classification::csv_choice(
                            item.csv_category_id.as_deref(),
                            classification,
                        )?;
                        let labels = classification
                            .map(|draft| draft.label_ids.as_slice())
                            .unwrap_or_else(|| {
                                if input.rules_revision.is_some() {
                                    suggestions.label_ids.as_slice()
                                } else {
                                    &[]
                                }
                            });
                        (category, labels)
                    } else if let Some(draft) = classification {
                        (draft.category_id.as_deref(), draft.label_ids.as_slice())
                    } else if input.rules_revision.is_some() {
                        if suggestions.conflict {
                            return Err(AppError::invalid(
                                "Rules suggest different categories. Choose a category in review.",
                            ));
                        }
                        (
                            suggestions.category_id.as_deref(),
                            suggestions.label_ids.as_slice(),
                        )
                    } else {
                        (None, &[][..])
                    };
                    classification::apply(&mut tx, &user.id, &id, category_id, label_ids).await?;
                    added_entries.push(rule_drafts::AddedEntry {
                        example: Candidate {
                            id: id.clone(),
                            date: row.date.clone(),
                            description,
                            amount_cents: row.cents.to_string(),
                        },
                        category_id: category_id.map(str::to_owned),
                        label_ids: label_ids.to_vec(),
                        rule_pattern: classification
                            .and_then(|draft| draft.rule_pattern.as_deref())
                            .map(str::trim),
                        suggestions: item.rule_suggestions,
                    });
                }
                // Initial assignments are part of the import, not subsequent edits.
                history::link(&mut tx, &batch, &user.id, &id, "added").await?;
                outcome.added += 1;
                if !mark_transfer {
                    if row.cents > 0 {
                        income.push(row.cents);
                    } else {
                        spending.push(-row.cents);
                    }
                }
                let month = row.date[..7].to_owned();
                if outcome
                    .latest_month
                    .as_ref()
                    .is_none_or(|current| current < &month)
                {
                    outcome.latest_month = Some(month);
                }
                (Some(id), "accepted")
            }
        };
        record(
            &mut tx,
            &user.id,
            input.source_id.as_deref(),
            &hash,
            &row,
            id.as_deref(),
            disposition,
            snapshot.as_deref(),
        )
        .await?;
    }
    outcome.income_cents = crate::domain::checked_total(income)?.to_string();
    outcome.spending_cents = crate::domain::checked_total(spending)?.to_string();
    sqlx::query(
        "UPDATE import_batches SET added=?,matched=?,known=?,excluded=? WHERE id=? AND user_id=?",
    )
    .bind(outcome.added as i64)
    .bind(outcome.matched as i64)
    .bind(outcome.known as i64)
    .bind(outcome.excluded as i64)
    .bind(&batch)
    .bind(&user.id)
    .execute(&mut *tx)
    .await?;
    outcome.rule_drafts = rule_drafts::build(&added_entries, input.source_id.as_deref());
    tx.commit().await?;
    Ok(Json(outcome))
}

#[allow(clippy::too_many_arguments)]
async fn record(
    conn: &mut SqliteConnection,
    user: &str,
    source: Option<&str>,
    hash: &str,
    row: &Row,
    id: Option<&str>,
    disposition: &str,
    interpretation: Option<&str>,
) -> Result<()> {
    sqlx::query("INSERT INTO import_records(user_id,scope_id,source_id,file_hash,record_number,external_id,date,description,amount_cents,transaction_id,disposition,interpretation) VALUES(?,?,?,?,?,?,?,?,?,?,?,?) ON CONFLICT(user_id,scope_id,file_hash,record_number) DO NOTHING")
        .bind(user).bind(source.unwrap_or("")).bind(source).bind(hash).bind(row.record as i64).bind(&row.external_id).bind(&row.date).bind(&row.description).bind(row.cents).bind(id).bind(disposition).bind(interpretation).execute(conn).await?;
    Ok(())
}
