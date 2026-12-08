use crate::{args::Args, config::Config};
use clap::CommandFactory;
use color_eyre::eyre::{self, WrapErr};
use std::io;
use update_informer::{Check, registry};

mod aerocloud;
mod args;
mod commands;
mod config;
mod fmt;
mod http;
mod progress;
mod retry;
mod tracing;
mod upload;
mod utils;
mod workspace;

#[tokio::main(flavor = "current_thread")]
async fn main() -> eyre::Result<()> {
    color_eyre::install()?;

    let args = Args::parse_with_sources();

    crate::tracing::init(&args).wrap_err("initializing tracing")?;

    if !(args.json || args.skip_update_check) {
        // `update-informer` uses `reqwest::blocking`, which owns a tokio runtime
        // that panics if dropped inside an async context: run it off the runtime.
        tokio::task::spawn_blocking(check_for_new_version)
            .await
            .wrap_err("checking for new version")?;
    }

    let result = run(&args).await;

    if let Some(logs) = crate::tracing::log_buffer() {
        eprintln!("Logs written to `{}`", logs.path().display());
    }

    result
}

async fn run(args: &Args) -> eyre::Result<()> {
    let config = Config::load(args).await?;

    match args.scope {
        args::Scope::Config { ref command } => {
            commands::config::run(args, config, command).await?;
        }
        args::Scope::AeroCloud { ref command } => {
            let token_source = config.aerocloud_token_source.clone();

            commands::aerocloud::run(args, config, command)
                .await
                .map_err(|err| {
                    aerocloud::with_token_hint(err, token_source.as_ref())
                })?;
        }
        args::Scope::GenerateCompletions { shell } => {
            let mut args = Args::command();
            let name = args.get_name().to_string();
            clap_complete::generate(shell, &mut args, name, &mut io::stdout());
        }
        args::Scope::GenerateManpage { ref dest } => {
            let cmd = Args::command();
            clap_mangen::generate_to(cmd, dest)?;
        }
    }

    Ok(())
}

fn check_for_new_version() {
    let current_version = env!("CARGO_PKG_VERSION");

    let informer =
        update_informer::new(registry::GitHub, "nablaflow/cli", current_version);

    if let Ok(Some(new_version)) = informer.check_version() {
        eprintln!(
            "⚡️ A new release is available: v{current_version} -> {new_version}. See https://github.com/nablaflow/cli/releases. ⚡️\n"
        );
    }
}
