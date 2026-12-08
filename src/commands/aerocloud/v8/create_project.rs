use crate::{
    aerocloud::{
        new_idempotency_key,
        types::{
            ComparisonSettingsV8, CreateProjectV8Params, ProjectV8Mode,
            ProjectV8Profile,
        },
        v8::V8Client,
    },
    args::Args,
    fmt::link,
};
use color_eyre::eyre::{self, WrapErr, bail};

pub async fn run(
    args: &Args,
    client: &V8Client,
    name: &str,
    description: Option<&str>,
    profile: ProjectV8Profile,
    mode: ProjectV8Mode,
    comparison_settings: Option<&str>,
) -> eyre::Result<()> {
    let comparison_settings =
        parse_comparison_settings(mode, comparison_settings)?;
    let idempotency_key = new_idempotency_key();

    let project = client
        .projects_v8_create(
            &idempotency_key,
            &CreateProjectV8Params {
                name: name.into(),
                description: description.map(ToOwned::to_owned),
                profile,
                mode,
                comparison_settings,
            },
        )
        .await?
        .into_inner();

    if args.json {
        println!("{}", serde_json::to_string(&project)?);
    } else {
        println!(
            "Created project `{}` ({}, {}) with id {} {}",
            project.name,
            project.profile,
            project.mode,
            project.id,
            link(&project.browser_url)
        );
    }

    Ok(())
}

/// Comparison settings are required in comparison mode, and refused in exploration mode.
fn parse_comparison_settings(
    mode: ProjectV8Mode,
    settings: Option<&str>,
) -> eyre::Result<Option<ComparisonSettingsV8>> {
    match (mode, settings) {
        (ProjectV8Mode::Comparison, Some(settings)) => Ok(Some(
            serde_json::from_str(settings)
                .wrap_err("failed to parse comparison settings")?,
        )),
        (ProjectV8Mode::Comparison, None) => {
            bail!("projects in comparison mode require `--comparison-settings`")
        }
        (ProjectV8Mode::Exploration, Some(_)) => bail!(
            "projects in exploration mode don't take `--comparison-settings`: their simulations choose every setting"
        ),
        (ProjectV8Mode::Exploration, None) => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::{ProjectV8Mode, parse_comparison_settings};

    const EXAMPLE: &str = include_str!(
        "../../../../examples/aerocloud/v8/comparison_settings.json"
    );

    #[test]
    fn comparison_requires_settings() {
        assert!(
            parse_comparison_settings(ProjectV8Mode::Comparison, Some(EXAMPLE))
                .unwrap()
                .is_some()
        );
        assert!(
            parse_comparison_settings(ProjectV8Mode::Comparison, None).is_err()
        );
    }

    #[test]
    fn exploration_refuses_settings() {
        assert!(
            parse_comparison_settings(ProjectV8Mode::Exploration, None)
                .unwrap()
                .is_none()
        );
        assert!(
            parse_comparison_settings(ProjectV8Mode::Exploration, Some(EXAMPLE))
                .is_err()
        );
    }
}
