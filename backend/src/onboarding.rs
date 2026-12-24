use crate::{
    AppState, auth, classification,
    error::{AppError, Result},
    settings_portability,
};
use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqliteConnection};
use tower_sessions::Session;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
enum Step {
    Appearance,
    Settings,
    Starters,
    Restored,
    Complete,
}

#[derive(Clone, Copy, Deserialize, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub(crate) enum Palette {
    Sage,
    Slate,
    Lavender,
    Sand,
    Clay,
}

#[derive(FromRow, Serialize)]
struct Progress {
    step: Step,
    deferred: bool,
    palette: Option<Palette>,
}

#[derive(Serialize)]
pub struct Status {
    #[serde(flatten)]
    progress: Progress,
    can_restore: bool,
    has_classification_setup: bool,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Action {
    Appearance {
        palette: Palette,
    },
    StartFresh,
    ApplyStarters {
        categories: Vec<String>,
        labels: Vec<String>,
    },
    Finish,
    Defer,
    Resume,
}

async fn progress(conn: &mut SqliteConnection, owner: &str) -> Result<Progress> {
    Ok(
        sqlx::query_as("SELECT step,deferred,palette FROM account_onboarding WHERE user_id=?")
            .bind(owner)
            .fetch_optional(conn)
            .await?
            .unwrap_or(Progress {
                step: Step::Appearance,
                deferred: false,
                palette: None,
            }),
    )
}

async fn status(conn: &mut SqliteConnection, owner: &str, progress: Progress) -> Result<Status> {
    let (can_restore, has_classification_setup) = if progress.step == Step::Complete {
        (false, false)
    } else {
        (
            !settings_portability::has_settings_or_entries(conn, owner).await?,
            classification::has_setup(conn, owner).await?,
        )
    };
    Ok(Status {
        progress,
        can_restore,
        has_classification_setup,
    })
}

async fn save(conn: &mut SqliteConnection, owner: &str, progress: &Progress) -> Result<()> {
    sqlx::query(
        "INSERT INTO account_onboarding(user_id,step,deferred,palette) VALUES(?,?,?,?)
         ON CONFLICT(user_id) DO UPDATE SET step=excluded.step,deferred=excluded.deferred,palette=excluded.palette",
    )
    .bind(owner)
    .bind(progress.step)
    .bind(progress.deferred)
    .bind(progress.palette)
    .execute(conn)
    .await?;
    Ok(())
}

fn changed() -> AppError {
    AppError::new(
        StatusCode::CONFLICT,
        "Setup has already moved to another step. Reload to continue.",
    )
}

pub async fn get(State(state): State<AppState>, session: Session) -> Result<Json<Status>> {
    let user = auth::user(&session, &state.pool).await?;
    let mut tx = state.pool.begin().await?;
    let progress = progress(&mut tx, &user.id).await?;
    let result = status(&mut tx, &user.id, progress).await?;
    tx.commit().await?;
    Ok(Json(result))
}

pub(crate) async fn update(
    State(state): State<AppState>,
    session: Session,
    Json(action): Json<Action>,
) -> Result<Json<Status>> {
    let user = auth::user(&session, &state.pool).await?;
    let mut tx = state.pool.begin_with("BEGIN IMMEDIATE").await?;
    let mut progress = progress(&mut tx, &user.id).await?;
    if progress.step != Step::Complete {
        match action {
            Action::Defer => progress.deferred = true,
            Action::Resume => progress.deferred = false,
            _ if progress.deferred => return Err(changed()),
            Action::Appearance { palette } if progress.step == Step::Appearance => {
                progress.palette = Some(palette);
                progress.step = Step::Settings;
            }
            Action::StartFresh if progress.step == Step::Settings => progress.step = Step::Starters,
            Action::ApplyStarters { categories, labels } if progress.step == Step::Starters => {
                if classification::has_setup(&mut tx, &user.id).await? {
                    return Err(AppError::new(
                        StatusCode::CONFLICT,
                        "Categories or labels are already set up. Reload to finish setup.",
                    ));
                }
                classification::apply_setup(&mut tx, &user.id, categories, labels).await?;
                progress.step = Step::Complete;
            }
            Action::Finish => progress.step = Step::Complete,
            _ => return Err(changed()),
        }
        save(&mut tx, &user.id, &progress).await?;
    }
    let result = status(&mut tx, &user.id, progress).await?;
    tx.commit().await?;
    Ok(Json(result))
}

// Called inside the settings restore transaction so even a valid empty snapshot advances setup.
pub async fn settings_restored(conn: &mut SqliteConnection, owner: &str) -> Result<()> {
    let mut progress = progress(conn, owner).await?;
    if progress.step != Step::Settings || progress.deferred {
        return Err(changed());
    }
    progress.step = Step::Restored;
    save(conn, owner, &progress).await
}
