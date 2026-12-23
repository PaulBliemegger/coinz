use clap::{Parser, Subcommand};
use coinz::{
    Config,
    accounts::{self, Action},
    auth, db,
};
use std::{
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};
use tracing_subscriber::{
    EnvFilter,
    filter::{FilterExt, filter_fn},
    fmt::MakeWriter,
    prelude::*,
};

const DEFAULT_LOG: &str = "coinz=info";

#[derive(Parser)]
#[command(version, about = "A little clarity for your coinz")]
struct Cli {
    #[arg(long, env = "COINZ_DATA_DIR", default_value = "data", global = true)]
    data_dir: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Serve the web app and API.
    Serve {
        #[arg(long, env = "COINZ_BIND", default_value = "127.0.0.1:3000")]
        bind: String,
        #[arg(long, env = "COINZ_ORIGIN", default_value = "http://localhost:3000")]
        origin: String,
        #[arg(long, env = "COINZ_STATIC_DIR", default_value = "frontend/build")]
        static_dir: PathBuf,
        #[arg(long, env = "COINZ_COOKIE_SECURE", default_value = "false")]
        secure_cookie: bool,
    },
    /// Create a local user. Passwords are prompted for, never passed as arguments.
    CreateUser(Credentials),
    /// Change a local user's password and invalidate all their sessions.
    ResetPassword(Credentials),
    /// List local usernames.
    ListUsers,
    /// Clear all account data and restart setup, keeping the login and password.
    ResetUser { username: String },
    /// Permanently remove a local login and all its account data.
    DeleteUser { username: String },
}

#[derive(clap::Args)]
struct Credentials {
    username: String,
    /// Read the password from standard input instead of prompting twice.
    #[arg(long)]
    password_stdin: bool,
}

#[tokio::main]
async fn main() -> Result<ExitCode, Box<dyn std::error::Error + Send + Sync>> {
    let verbosity = EnvFilter::try_from_default_env().unwrap_or_else(|_| DEFAULT_LOG.into());
    logging_subscriber(verbosity, io::stdout).init();
    let args = Cli::parse();
    let reset = matches!(args.command, Command::ResetPassword(_));
    match args.command {
        Command::CreateUser(Credentials {
            username,
            password_stdin,
        })
        | Command::ResetPassword(Credentials {
            username,
            password_stdin,
        }) => {
            let pool = db::connect(&args.data_dir).await?;
            let password = if password_stdin {
                let mut password = String::new();
                io::stdin().take(1024).read_to_string(&mut password)?;
                password.trim_end_matches(['\r', '\n']).to_owned()
            } else {
                let password = rpassword::prompt_password("Password (at least 12 characters): ")?;
                if password != rpassword::prompt_password("Confirm password: ")? {
                    return Err("Passwords do not match.".into());
                }
                password
            };
            if reset {
                auth::reset_password(&pool, &username, &password).await?;
                println!("Password reset. Existing sessions are invalid.");
            } else {
                let user = auth::create_user(&pool, &username, &password).await?;
                println!("Created user {}.", user.username);
            }
        }
        Command::ListUsers => {
            let pool = db::connect(&args.data_dir).await?;
            let users = accounts::list(&pool).await?;
            if users.is_empty() {
                println!("No local users.");
            }
            for username in users {
                println!("{username}");
            }
        }
        Command::ResetUser { username } => {
            change_account(&args.data_dir, &username, Action::Reset).await?;
        }
        Command::DeleteUser { username } => {
            change_account(&args.data_dir, &username, Action::Delete).await?;
        }
        Command::Serve {
            bind,
            origin,
            static_dir,
            secure_cookie,
        } => {
            tracing::info!("coinz is starting");
            if let Err(error_category) = serve(
                &args.data_dir,
                &bind,
                Config {
                    origin: origin.trim_end_matches('/').to_owned(),
                    secure_cookie,
                    static_dir,
                },
            )
            .await
            {
                tracing::error!(error_category, "coinz server failed");
                return Ok(ExitCode::FAILURE);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

async fn change_account(
    directory: &Path,
    username: &str,
    action: Action,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let pool = db::connect(directory).await?;
    let preview = accounts::preview(&pool, username, action).await?;
    println!("Account: {}", preview.username());
    println!("Data directory: {}", directory.display());
    match action {
        Action::Delete => println!("DELETE the login and all account data permanently."),
        Action::Reset => {
            println!("RESET all account data and restart setup. The login and password are kept.")
        }
    }
    println!("All sessions will end. All setup, history and relationships will be removed.");
    for (label, count) in &preview.counts {
        println!("{label}: {count}");
    }
    println!("This cannot be undone. Verify your backup before continuing.");
    print!(
        "Type {} to confirm, or press Enter to cancel: ",
        preview.username()
    );
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    preview
        .confirm(&pool, input.trim_end_matches(['\r', '\n']))
        .await?;
    match action {
        Action::Delete => println!("Account deleted."),
        Action::Reset => println!("Account reset. Sign in again to start setup."),
    }
    Ok(())
}

fn logging_subscriber(
    verbosity: EnvFilter,
    writer: impl for<'a> MakeWriter<'a> + Send + Sync + 'static,
) -> impl tracing::Subscriber + Send + Sync {
    tracing_subscriber::registry().with(
        tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_writer(writer)
            .with_filter(
                // Dependency diagnostics can print session data, SQL details, or raw request URIs.
                filter_fn(|metadata| {
                    metadata.target() == "coinz" || metadata.target().starts_with("coinz::")
                })
                .and(verbosity),
            ),
    )
}

async fn serve(data_dir: &Path, bind: &str, config: Config) -> Result<(), &'static str> {
    let origin: axum::http::Uri = config.origin.parse().map_err(|_| "invalid_origin")?;
    if !matches!(origin.scheme_str(), Some("http" | "https"))
        || origin.authority().is_none()
        || origin.path() != "/"
    {
        return Err("invalid_origin");
    }
    let shutdown = shutdown_signal().map_err(|_| "signal_init")?;
    let pool = db::connect(data_dir).await.map_err(|_| "database_init")?;
    let app = coinz::app(pool.clone(), config)
        .await
        .map_err(|_| "app_init")?;
    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .map_err(|_| "listener_bind")?;
    let listen_address = listener.local_addr().map_err(|_| "listener_address")?;
    tracing::info!(%listen_address, "coinz is ready");
    let result = axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            shutdown.await;
            tracing::info!("shutdown requested, draining HTTP requests");
        })
        .await;
    pool.close().await;
    result.map_err(|_| "serve")?;
    tracing::info!("coinz stopped, SQLite pool closed");
    Ok(())
}

#[cfg(unix)]
fn shutdown_signal() -> io::Result<impl Future<Output = ()>> {
    use tokio::signal::unix::{SignalKind, signal};

    // Register before startup work so container PID 1 can receive Docker's stop signal.
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    Ok(async move {
        tokio::select! {
            _ = terminate.recv() => {},
            _ = interrupt.recv() => {},
        }
    })
}

#[cfg(not(unix))]
fn shutdown_signal() -> io::Result<impl Future<Output = ()>> {
    Ok(async {
        if tokio::signal::ctrl_c().await.is_err() {
            tracing::error!("failed to listen for Ctrl-C");
        }
    })
}

#[cfg(test)]
#[path = "main/tests.rs"]
mod tests;
