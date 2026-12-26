use std::error::Error;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use clap::{Parser, Subcommand};
use food_diary::db::Db;
use food_diary::{App, Settings, auth, demo, invites, router};
use jiff::{SignedDuration, Timestamp};
use tokio::net::TcpListener;

/// A private, self-hosted food and digestion diary.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// The file that holds the whole diary.
    #[arg(long, env = "FOOD_DIARY_DB", default_value = "food-diary.db", global = true)]
    db: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run the web server.
    Serve {
        /// Address to listen on. The default is reachable from this computer only.
        #[arg(long, env = "FOOD_DIARY_LISTEN", default_value = "127.0.0.1:8080")]
        listen: SocketAddr,
        /// Let anyone who can reach the server create an account.
        #[arg(long, env = "FOOD_DIARY_OPEN_SIGNUP")]
        open_signup: bool,
        /// Offer a demo with sample data, in an account that is deleted after a day.
        #[arg(long, env = "FOOD_DIARY_DEMO")]
        demo: bool,
    },
    /// Manage the codes that let other people create an account.
    #[command(subcommand)]
    Invite(Invite),
    /// Save a consistent copy of the diary. Safe while the server is running.
    Backup { target: PathBuf },
    /// Give an account a new random password and sign it out everywhere.
    ResetPassword { username: String },
}

#[derive(Subcommand)]
enum Invite {
    /// Create a code.
    New {
        /// How many accounts it can create.
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
        uses: u32,
        /// Days until it stops working. Without this it never expires.
        #[arg(long)]
        days: Option<u32>,
        /// A reminder of who it is for.
        note: Option<String>,
    },
    /// Show every code and whether it still works.
    List,
    /// Stop a code from working. Accounts already created with it are unaffected.
    Revoke { code: String },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let cli = Cli::parse();
    // Only the server creates a diary; anywhere else a missing file is a wrong path.
    if !matches!(cli.command, Command::Serve { .. }) && !cli.db.exists() {
        return Err(format!("there is no diary at {}", cli.db.display()).into());
    }
    let db = Db::open(&cli.db).map_err(|e| format!("cannot open {}: {e}", cli.db.display()))?;

    match cli.command {
        Command::Serve { listen, open_signup, demo } => {
            serve(db, &cli.db, listen, Settings { open_signup, demo }).await?;
        }
        Command::Invite(Invite::New { uses, days, note }) => {
            let expires = days.map(|days| {
                let lifetime = SignedDuration::from_hours(24 * i64::from(days));
                Timestamp::now().saturating_add(lifetime).unwrap_or(Timestamp::MAX).as_microsecond()
            });
            let code = db
                .run_blocking(|conn| invites::create(conn, note.as_deref(), Some(uses), expires))?;
            println!("{code}\n\nShare it as a link: <your address>/register?invite={code}");
        }
        Command::Invite(Invite::List) => {
            for invite in db.run_blocking(invites::list)? {
                let limit = invite.max_uses.map_or("unlimited".into(), |max| max.to_string());
                println!(
                    "{}  {:8}  used {} of {limit}  {}",
                    invite.code,
                    invite.status,
                    invite.uses,
                    invite.note.unwrap_or_default()
                );
            }
        }
        Command::Invite(Invite::Revoke { code }) => {
            db.run_blocking(|conn| invites::revoke(conn, &code))?;
            println!("Revoked.");
        }
        Command::Backup { target } => {
            db.backup(&target).map_err(|e| format!("cannot write {}: {e}", target.display()))?;
            println!("Saved {}", target.display());
        }
        Command::ResetPassword { username } => {
            let password = invites::random_code(16)?;
            db.run_blocking(|conn| auth::reset_password(conn, &username, &password))?;
            println!("New password for {username}: {password}");
        }
    }
    Ok(())
}

async fn serve(
    db: Db,
    path: &Path,
    listen: SocketAddr,
    settings: Settings,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let listener =
        TcpListener::bind(listen).await.map_err(|e| format!("cannot listen on {listen}: {e}"))?;
    let address = listener.local_addr()?;
    println!("Food diary is running on http://{address}");
    // The code itself is never printed here, because this output usually ends up in a log.
    if !settings.open_signup && !db.run_blocking(auth::has_users)? {
        // As this process was started, so that the command works when copied, wherever the
        // program and the diary are.
        let program = std::env::args().next().unwrap_or_else(|| "food-diary".into());
        println!("\nThere is no account yet. To create yours, run this in a second terminal:");
        println!("  {program} --db {} invite new", path.display());
    }
    tokio::spawn(delete_expired_demos(db.clone()));
    let app = router(App::new(db, settings));
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(shutdown())
        .await?;
    Ok(())
}

/// Also runs where the demo is off, in case it was on before.
async fn delete_expired_demos(db: Db) {
    let mut every = tokio::time::interval(Duration::from_secs(10 * 60));
    loop {
        every.tick().await;
        // A failure is already in the log, and the next round tries again.
        let _ = db.run(demo::delete_expired).await;
    }
}

async fn shutdown() {
    let interrupt = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        // Docker stops containers with SIGTERM.
        if let Ok(mut terminate) = signal(SignalKind::terminate()) {
            tokio::select! { _ = interrupt => {}, _ = terminate.recv() => {} }
            return;
        }
    }
    let _ = interrupt.await;
}
