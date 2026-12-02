use clap::{Parser, Subcommand};
use coinz::{Config, auth, db};
use std::{
    io::{self, Read},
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
    CreateUser {
        username: String,
        /// Read the password from stdin (useful with docker compose run -T).
        #[arg(long)]
        password_stdin: bool,
    },
}

#[tokio::main]
async fn main() -> Result<ExitCode, Box<dyn std::error::Error + Send + Sync>> {
    let verbosity = EnvFilter::try_from_default_env().unwrap_or_else(|_| DEFAULT_LOG.into());
    logging_subscriber(verbosity, io::stdout).init();
    let args = Cli::parse();
    match args.command {
        Command::CreateUser {
            username,
            password_stdin,
        } => {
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
            let user = auth::create_user(&pool, &username, &password).await?;
            println!("Created user {}.", user.username);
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
    let pool = db::connect(data_dir).await.map_err(|_| "database_init")?;
    let app = coinz::app(pool, config).await.map_err(|_| "app_init")?;
    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .map_err(|_| "listener_bind")?;
    let listen_address = listener.local_addr().map_err(|_| "listener_address")?;
    tracing::info!(%listen_address, "coinz is ready");
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .map_err(|_| "serve")
}

#[cfg(test)]
#[path = "main/tests.rs"]
mod tests;
