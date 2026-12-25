use crate::{
    domain,
    error::{AppError, Result},
    imports::profiles::Layout,
    settings_portability,
};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqliteConnection};
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

// The manifest is the complete v1 allowlist in foreign-key order. Only these
// static identifiers enter SQL. Ownership and derived keys never come from JSON.
struct Table {
    name: &'static str,
    fields: &'static [&'static str],
}
macro_rules! tables {
    ($($name:ident ($($field:ident),*)),* $(,)?) => {
        &[$(Table{name:stringify!($name),fields:&[$(stringify!($field)),*]}),*]
    };
}
const TABLES: &[Table] = tables![
    account_onboarding(step, deferred, palette),
    classification_setup(),
    label_rule_state(revision),
    transaction_sources(id, name, created_at),
    import_profiles(id, name, revision, layout),
    classifications(id, kind, name, color, archived),
    transactions(
        id,
        source_id,
        date,
        description,
        amount_cents,
        created_at,
        origin,
        is_transfer,
        revision
    ),
    refund_links(transaction_id, purchase_id),
    entry_categories(transaction_id, category_id),
    entry_labels(transaction_id, label_id),
    label_rules(
        id,
        name,
        operator,
        pattern,
        source_id,
        category_id,
        enabled,
        revision,
        pause_reason,
        mark_transfer
    ),
    label_rule_labels(rule_id, label_id),
    budget_months(month, savings_cents, revision),
    category_budgets(month, category_id, amount_cents),
    expected_income(id, month, name, amount_cents, complete),
    income_receipts(expected_id, transaction_id),
    import_batches(
        id,
        source_id,
        filename,
        created_at,
        start_date,
        end_date,
        added,
        matched,
        known,
        excluded,
        removed,
        interpretation
    ),
    import_batch_entries(batch_id, transaction_id, role, revision),
    import_records(
        source_id,
        file_hash,
        record_number,
        external_id,
        date,
        description,
        amount_cents,
        transaction_id,
        disposition,
        created_at,
        interpretation
    ),
    portable_entry_refs(reference, transaction_id),
    portable_source_refs(reference, source_id),
    portable_income_receipts(entry_ref, expected_id),
];

// serde's standard map accepts repeated keys and keeps the last value.
// Replacement files must never silently discard an earlier table or field.
#[derive(Serialize)]
#[serde(transparent)]
pub(super) struct UniqueMap<T>(BTreeMap<String, T>);
impl<T> std::ops::Deref for UniqueMap<T> {
    type Target = BTreeMap<String, T>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for UniqueMap<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct Fields<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Fields<T> {
            type Value = UniqueMap<T>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("unique backup fields")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut input: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut fields = BTreeMap::new();
                while let Some((key, value)) = input.next_entry()? {
                    if fields.insert(key, value).is_some() {
                        return Err(serde::de::Error::custom("Repeated backup field"));
                    }
                }
                Ok(UniqueMap(fields))
            }
        }
        d.deserialize_map(Fields(std::marker::PhantomData))
    }
}
type Record = UniqueMap<Option<String>>;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Backup {
    format: String,
    version: u32,
    #[serde(default = "crate::currency::euro")]
    pub currency: String,
    pub data: UniqueMap<Vec<Record>>,
}

pub(super) async fn snapshot(conn: &mut SqliteConnection, owner: &str) -> Result<Backup> {
    let mut data = BTreeMap::new();
    for table in TABLES {
        let mut columns = vec!["1".to_string()];
        columns.extend(
            table
                .fields
                .iter()
                .map(|name| format!("CAST({name} AS TEXT)")),
        );
        let sql = format!(
            "SELECT {} FROM {} WHERE user_id=? ORDER BY rowid",
            columns.join(","),
            table.name
        );
        let mut records = Vec::new();
        for row in sqlx::query(&sql).bind(owner).fetch_all(&mut *conn).await? {
            let mut record = BTreeMap::new();
            for (index, field) in table.fields.iter().enumerate() {
                record.insert(field.to_string(), row.try_get(index + 1)?);
            }
            records.push(UniqueMap(record));
        }
        data.insert(table.name.into(), records);
    }
    Ok(Backup {
        format: "coinz-backup".into(),
        version: 1,
        currency: crate::currency::current(conn, owner).await?,
        data: UniqueMap(data),
    })
}

fn invalid() -> AppError {
    AppError::invalid(
        "Invalid backup data or inconsistent relationships. Choose a complete Coinz backup.",
    )
}
fn required<'a>(row: &'a Record, key: &str) -> Result<&'a str> {
    row.get(key).and_then(|v| v.as_deref()).ok_or_else(invalid)
}
fn number(value: &str) -> Result<i64> {
    let n = value.parse::<i64>().map_err(|_| invalid())?;
    if n.to_string() != value || n == i64::MIN {
        return Err(invalid());
    }
    Ok(n)
}
fn validate(table: &Table, row: &Record) -> Result<()> {
    if row.len() != table.fields.len() {
        return Err(invalid());
    }
    for &field in table.fields {
        let Some(value) = row.get(field).ok_or_else(invalid)?.as_deref() else {
            // SQLite enforces required columns during the preview and replacement.
            continue;
        };
        match field {
            "id" | "entry_ref" | "reference" => {
                if !domain::canonical_reference(value) {
                    return Err(invalid());
                }
            }
            "created_at" => {
                chrono::DateTime::parse_from_rfc3339(value).map_err(|_| invalid())?;
            }
            "date" | "start_date" | "end_date" => {
                domain::date(value)?;
            }
            "description" if table.name == "transactions" => {
                domain::text(value, "Description", 200)?;
            }
            "external_id" if value.chars().count() > 200 => return Err(invalid()),
            "filename" => {
                domain::text(value, "Filename", 160)?;
                if value.contains(['/', '\\']) {
                    return Err(invalid());
                }
            }
            "layout" | "interpretation" => {
                serde_json::from_str::<Layout>(value)
                    .map_err(|_| invalid())?
                    .validate()?;
            }
            "file_hash" => {
                if value.len() != 64
                    || !value
                        .bytes()
                        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
                {
                    return Err(invalid());
                }
            }
            "amount_cents" | "savings_cents" => {
                if number(value)? == 0 && matches!(table.name, "transactions" | "import_records") {
                    return Err(invalid());
                }
            }
            "record_number" | "added" | "matched" | "known" | "excluded" | "removed"
            | "revision" => {
                let min = match field {
                    "record_number" => 2,
                    "revision"
                        if matches!(
                            table.name,
                            "label_rules" | "budget_months" | "import_profiles"
                        ) =>
                    {
                        1
                    }
                    _ => 0,
                };
                if !(min..=9_007_199_254_740_990).contains(&number(value)?) {
                    return Err(invalid());
                }
            }
            "is_transfer" | "mark_transfer" | "enabled" | "archived" | "complete" | "deferred"
                if !matches!(value, "0" | "1") =>
            {
                return Err(invalid());
            }
            _ => {}
        }
    }
    if table.name == "import_records"
        && (required(row, "disposition")? == "accepted") != row["transaction_id"].is_some()
    {
        return Err(invalid());
    }
    if table.name == "import_batches"
        && (row["start_date"].is_some() != row["end_date"].is_some()
            || row["start_date"] > row["end_date"]
            || number(required(row, "removed")?)? > number(required(row, "added")?)?)
    {
        return Err(invalid());
    }
    Ok(())
}

type Ids<'a> = HashMap<(&'static str, &'a str), String>;
fn target(table: &'static str, field: &str) -> Option<&'static str> {
    Some(match field {
        "id" => table,
        "transaction_id" | "purchase_id" => "transactions",
        "source_id" => "transaction_sources",
        "category_id" | "label_id" => "classifications",
        "expected_id" => "expected_income",
        "rule_id" => "label_rules",
        "batch_id" => "import_batches",
        _ => return None,
    })
}
impl Backup {
    pub(super) fn with_legacy_defaults(mut self) -> Self {
        if let Some(rules) = self.data.0.get_mut("label_rules") {
            for rule in rules {
                rule.0
                    .entry("mark_transfer".into())
                    .or_insert_with(|| Some("0".into()));
            }
        }
        self
    }

    fn ids(&self) -> Result<Ids<'_>> {
        if self.format != "coinz-backup" || self.version != 1 {
            return Err(AppError::invalid(
                "Choose a version 1 Coinz account backup.",
            ));
        }
        if self.data.len() != TABLES.len() {
            return Err(invalid());
        }
        let mut ids = Ids::new();
        for table in TABLES {
            for row in self.data.get(table.name).ok_or_else(invalid)? {
                validate(table, row)?;
                if table.fields.contains(&"id") {
                    let id = required(row, "id")?;
                    if ids
                        .insert((table.name, id), Uuid::new_v4().to_string())
                        .is_some()
                    {
                        return Err(invalid());
                    }
                }
            }
        }
        self.validate_history()?;
        Ok(ids)
    }

    fn validate_history(&self) -> Result<()> {
        let mut revisions = HashMap::new();
        for row in &self.data["transactions"] {
            revisions.insert(required(row, "id")?, number(required(row, "revision")?)?);
        }
        let mut memberships = HashSet::new();
        let mut creators = HashSet::new();
        let mut counts = HashMap::new();
        for row in &self.data["import_batch_entries"] {
            let batch = required(row, "batch_id")?;
            let added = required(row, "role")? == "added";
            let (total, deleted) = counts.entry(batch).or_insert((0i64, 0i64));
            if added {
                *total += 1;
            }
            if let Some(id) = row["transaction_id"].as_deref() {
                if !memberships.insert((batch, id))
                    || (added && !creators.insert(id))
                    || number(required(row, "revision")?)?
                        > *revisions.get(id).ok_or_else(invalid)?
                {
                    return Err(invalid());
                }
            } else if added {
                *deleted += 1;
            }
        }
        for row in &self.data["import_batches"] {
            let (added, deleted) = counts
                .get(required(row, "id")?)
                .copied()
                .unwrap_or_default();
            if number(required(row, "added")?)? != added
                || number(required(row, "removed")?)? > deleted
            {
                return Err(invalid());
            }
        }
        Ok(())
    }

    pub async fn invalidate_drafts(&self, conn: &mut SqliteConnection, owner: &str) -> Result<()> {
        // Old tabs must not be able to save against a coincidentally equal revision.
        for row in &self.data["budget_months"] {
            sqlx::query(
                "UPDATE budget_months SET revision=MAX(revision,?)+1 WHERE user_id=? AND month=?",
            )
            .bind(number(required(row, "revision")?)?)
            .bind(owner)
            .bind(required(row, "month")?)
            .execute(&mut *conn)
            .await?;
        }
        let previous = self.data["label_rule_state"]
            .first()
            .map(|r| number(required(r, "revision")?))
            .transpose()?
            .unwrap_or(0);
        sqlx::query("INSERT INTO label_rule_state(user_id,revision) VALUES(?,?) ON CONFLICT(user_id) DO UPDATE SET revision=MAX(revision+1,excluded.revision)")
            .bind(owner).bind(previous+1).execute(conn).await?;
        Ok(())
    }

    pub async fn replace(&self, conn: &mut SqliteConnection, owner: &str) -> Result<()> {
        let ids = self.ids()?;
        clear(conn, owner).await?;
        for table in TABLES {
            let mut columns = vec!["user_id"];
            columns.extend_from_slice(table.fields);
            match table.name {
                "classifications" => columns.push("name_key"),
                "import_records" => columns.push("scope_id"),
                _ => {}
            }
            let sql = format!(
                "INSERT INTO {}({}) VALUES({})",
                table.name,
                columns.join(","),
                vec!["?"; columns.len()].join(",")
            );
            for row in &self.data[table.name] {
                let mut query = sqlx::query(&sql).bind(owner);
                for &field in table.fields {
                    let mut value = row[field].as_deref();
                    if let (Some(kind), Some(key)) = (target(table.name, field), value) {
                        value = Some(ids.get(&(kind, key)).ok_or_else(invalid)?);
                    }
                    query = query.bind(value);
                }
                query = match table.name {
                    "classifications" => query.bind(required(row, "name")?.to_lowercase()),
                    "import_records" => query.bind(
                        row["source_id"]
                            .as_deref()
                            .map(|id| ids[&("transaction_sources", id)].as_str())
                            .unwrap_or(""),
                    ),
                    _ => query,
                };
                query.execute(&mut *conn).await.map_err(|e| match &e {
                    sqlx::Error::Database(db)
                        if db.code().is_some_and(|code| {
                            code.parse::<i32>().is_ok_and(|n| n & 255 == 19)
                        }) =>
                    {
                        invalid()
                    }
                    _ => e.into(),
                })?;
            }
        }
        // Assignment triggers run on insertion. Restore the actual edit baseline
        // only after all assignments, so batch removal still protects later edits.
        for row in &self.data["transactions"] {
            sqlx::query("UPDATE transactions SET revision=? WHERE user_id=? AND id=?")
                .bind(required(row, "revision")?)
                .bind(owner)
                .bind(&ids[&("transactions", required(row, "id")?)])
                .execute(&mut *conn)
                .await?;
        }
        // Ordinary CSV exports use the local ID until an alias exists.
        for (entities, aliases, key) in [
            ("transactions", "portable_entry_refs", "transaction_id"),
            ("transaction_sources", "portable_source_refs", "source_id"),
        ] {
            let linked = self.data[aliases]
                .iter()
                .map(|row| required(row, key))
                .collect::<Result<HashSet<_>>>()?;
            let sql = format!("INSERT INTO {aliases}(user_id,reference,{key}) VALUES(?,?,?)");
            for row in &self.data[entities] {
                let old = required(row, "id")?;
                if !linked.contains(old) {
                    sqlx::query(&sql)
                        .bind(owner)
                        .bind(old)
                        .bind(&ids[&(entities, old)])
                        .execute(&mut *conn)
                        .await
                        .map_err(|_| invalid())?;
                }
            }
        }
        if sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM income_receipts r JOIN transactions t ON t.id=r.transaction_id AND t.user_id=r.user_id WHERE r.user_id=? AND t.is_transfer)").bind(owner).fetch_one(&mut *conn).await?{return Err(invalid())}
        crate::refunds::validate(conn, owner).await?;
        settings_portability::snapshot(conn, owner)
            .await?
            .validate()?;
        Ok(())
    }
}

pub(super) async fn clear(conn: &mut SqliteConnection, owner: &str) -> Result<()> {
    for table in TABLES.iter().rev() {
        sqlx::query(&format!("DELETE FROM {} WHERE user_id=?", table.name))
            .bind(owner)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}
