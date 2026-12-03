//! Server entry point: the headless program around the server library.

mod cli;
mod model_admin;
mod user_admin;

use std::{
    error::Error,
    sync::Arc,
    sync::atomic::{AtomicBool, Ordering},
};
use veltrunox_server::{
    Seed, config::Config, downloadable_models, listen, network_discovery, open_store, prepare_tls,
    start_core, with_cors, with_web_app,
};
use veltrunox_server_adapters::{
    Argon2Hasher, ModelFiles, RandomTokens, SqliteStore, SystemWallClock, router,
};
use veltrunox_server_app::AccountService;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let invocation = cli::parse(std::env::args().skip(1)).unwrap_or_else(|usage| {
        eprintln!("{usage}");
        std::process::exit(2);
    });
    let config = Config::load(invocation.config.as_deref()).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(2);
    });
    match invocation.command {
        cli::Command::Users(command) => return administer_users(open_store(&config)?, &command),
        cli::Command::Models(command) => {
            administer_models(&config, &command);
            return Ok(());
        }
        cli::Command::Serve => {}
    }
    let app = start_core(&config, Seed::Samples)?.with_discovery(network_discovery());
    let presence = app.presence.clone();
    let tls = prepare_tls(&config)?;
    let secure = tls.is_some();
    let fingerprint = tls
        .as_ref()
        .and_then(|tls| tls.authority_fingerprint())
        .map(str::to_owned);
    let scheme = if secure { "https" } else { "http" };
    let routes = with_web_app(
        with_cors(router(app), config.allowed_origin.as_deref()),
        config.web_dir.as_deref(),
    );
    let (address, serving) = listen(&config.address, routes, tls)?;
    println!("listening on {scheme}://{}", config.address);
    // Only this machine reaches a loopback address; there is nobody to announce it to.
    if !address.ip().is_loopback() {
        match presence.endpoint_opened(address.port(), secure, fingerprint) {
            Ok(()) if presence.announced() => println!("announced on the local network"),
            Ok(()) => println!("not announced on the local network: switched off"),
            Err(error) => eprintln!("not announced on the local network: {error}"),
        }
    }
    serving.await?;
    Ok(())
}

/// Runs one model command in the data directory and ends the process on failure.
fn administer_models(config: &Config, command: &cli::ModelCommand) {
    let result = model_admin::run(
        model_admin::Context {
            entries: downloadable_models(config),
            files: Arc::new(ModelFiles::new(&config.model_directory())),
            input: &mut std::io::stdin().lock(),
            output: &mut std::io::stdout(),
            interrupt: &flag_set_by_ctrl_c,
        },
        command,
    );
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

/// From now on Ctrl+C sets the flag instead of ending the program, so that a download can
/// remove what it has written.
fn flag_set_by_ctrl_c() -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    let set = flag.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            set.store(true, Ordering::Relaxed);
        }
    });
    flag
}

/// Runs one user command against the database and ends the process on failure.
fn administer_users(
    store: Arc<SqliteStore>,
    command: &cli::UserCommand,
) -> Result<(), Box<dyn Error>> {
    let accounts = AccountService::new(
        store.clone(),
        store,
        Arc::new(Argon2Hasher::new()),
        Arc::new(RandomTokens),
        Arc::new(SystemWallClock),
    )?;
    let result = user_admin::run(
        &accounts,
        command,
        &mut user_admin::TerminalPasswords,
        &mut std::io::stdout(),
    );
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
    Ok(())
}
