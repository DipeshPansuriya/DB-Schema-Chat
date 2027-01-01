//! The app at `http://127.0.0.1:5080` (or `DBSC_PORT`; `BindAddress` and `PublicHost` for a server), with the settings and `.env` of the project it is started in.

use std::net::SocketAddr;
use std::process::ExitCode;

use dbsc_web::{Settings, find_project_root};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::registry().with(tracing_subscriber::fmt::layer()).with(dbsc_app::log_filter()).init();
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), String> {
    let folder = std::env::current_dir().map_err(|e| format!("The current folder cannot be read: {e}"))?;
    let project = find_project_root(&folder);
    let settings = Settings::load(project.as_deref());
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => {}
        ["--reset-password", email] => {
            let password = dbsc_app::reset_password(&settings, &project.unwrap_or(folder), email)?;
            println!("New password: {password}");
            println!("It is shown only now. Sign in with it, then change it under Admin.");
            println!("If the app is running and says to wait after failed sign-ins, stop it and start it again.");
            return Ok(());
        }
        _ => return Err("Usage: ./run.command [--reset-password <email>]".into()),
    }
    let port = dbsc_app::port(&settings)?;
    let address = SocketAddr::new(settings.network()?.bind, port);
    let router = dbsc_app::router(&settings, &project.unwrap_or(folder))?;
    tracing::info!("Starting at http://{address}");
    tokio::select! {
        ended = dbsc_web::serve(router, address) => ended.map_err(|e| format!("Cannot serve on {address}: {e}")),
        () = terminated() => Ok(()),
    }
}

/// `serve` ends on Ctrl+C; this ends the app the same way when it is told to stop by its pid.
async fn terminated() {
    #[cfg(unix)]
    if let Ok(mut signal) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
        signal.recv().await;
        return;
    }
    std::future::pending().await
}
