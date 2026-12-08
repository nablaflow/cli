use crate::{
    aerocloud,
    args::Args,
    config::{Config, Token},
};
use color_eyre::eyre::{self, WrapErr};
use reqwest::{Client, header};
use std::time::Duration;

static USER_AGENT: &str = concat!("nf-cli", "/", env!("CARGO_PKG_VERSION"),);
static TOKEN_HEADER: &str = "x-nablaflow-token";

/// Finalising a model keeps the request open until processing is done, which can take up to
/// 10 minutes.
const FINALISE_HTTP_TIMEOUT: Duration = Duration::from_mins(15);

pub fn build_aerocloud_client(
    config: &Config,
    args: &Args,
) -> eyre::Result<aerocloud::Client> {
    build_aerocloud_client_with_timeout(config, &args.api_http_timeout())
}

pub fn build_aerocloud_finalise_client(
    config: &Config,
    args: &Args,
) -> eyre::Result<aerocloud::Client> {
    build_aerocloud_client_with_timeout(
        config,
        &args.api_http_timeout().max(FINALISE_HTTP_TIMEOUT),
    )
}

fn build_aerocloud_client_with_timeout(
    config: &Config,
    timeout: &Duration,
) -> eyre::Result<aerocloud::Client> {
    let base_url = config.hostname().join("/aerocloud")?;

    let http_client =
        build_http_client(Some(config.aerocloud_token_or_fail()?), timeout)?;

    Ok(aerocloud::Client::new_with_client(
        base_url.as_ref(),
        http_client,
    ))
}

pub fn build_file_upload_client(args: &Args) -> eyre::Result<Client> {
    build_http_client(None, &args.file_upload_http_timeout())
}

fn build_http_client(
    token: Option<&Token>,
    timeout: &Duration,
) -> eyre::Result<Client> {
    let mut headers = header::HeaderMap::new();

    if let Some(token) = token {
        let mut token_value = header::HeaderValue::from_str(token)
            .wrap_err("setting token when building http client")?;
        token_value.set_sensitive(true);
        headers.insert(TOKEN_HEADER, token_value);
    }

    let builder = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(*timeout)
        .default_headers(headers);

    // NOTE: only in debug builds, to reach local environments with self-signed certs.
    #[cfg(debug_assertions)]
    let builder = builder.danger_accept_invalid_certs(
        std::env::var_os("NF_DANGER_ACCEPT_INVALID_CERTS").is_some(),
    );

    builder.build().wrap_err("building http client")
}
