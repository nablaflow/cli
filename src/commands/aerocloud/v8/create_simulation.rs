use crate::{
    aerocloud::{
        fmt, new_idempotency_key,
        types::{
            ComparisonSimulationV8Params, CreateSimulationV8Params,
            ExplorationSimulationV8Params, Id,
        },
        v8::V8Client,
    },
    args::Args,
    fmt::link,
};
use color_eyre::eyre::{self, WrapErr, bail};
use serde_json::Value;

pub async fn run(
    args: &Args,
    client: &V8Client,
    project_id: Option<Id>,
    draft: bool,
    params: &str,
) -> eyre::Result<()> {
    let params = parse_params(params, project_id)?;
    let idempotency_key = new_idempotency_key();

    let sim = if draft {
        client
            .simulations_v8_create_draft(&idempotency_key, &params)
            .await?
    } else {
        client
            .simulations_v8_create(&idempotency_key, &params)
            .await?
    }
    .into_inner();

    if args.json {
        println!("{}", serde_json::to_string(&sim)?);
    } else {
        println!(
            "Created simulation `{}` with id {} ({}) {}",
            sim.name,
            sim.id,
            fmt::human_simulation_status_v8(sim.status),
            link(&sim.browser_url)
        );
    }

    Ok(())
}

/// Parses params into the variant named by `mode`.
///
/// `CreateSimulationV8Params` is untagged, so parsing it directly only says that no variant
/// matched, instead of what is wrong with the intended one.
fn parse_params(
    params: &str,
    project_id: Option<Id>,
) -> eyre::Result<CreateSimulationV8Params> {
    let mut value: Value =
        serde_json::from_str(params).wrap_err("failed to parse json")?;

    let Some(obj) = value.as_object_mut() else {
        bail!("params must be a json object");
    };

    if let Some(id) = project_id {
        obj.insert("project_id".into(), serde_json::to_value(id)?);
    }

    let params = match obj.get("mode").and_then(Value::as_str) {
        Some("exploration") => {
            CreateSimulationV8Params::ExplorationSimulationV8Params(
                serde_json::from_value::<ExplorationSimulationV8Params>(value)
                    .wrap_err("invalid params for an exploration simulation")?,
            )
        }
        Some("comparison") => {
            CreateSimulationV8Params::ComparisonSimulationV8Params(
                serde_json::from_value::<ComparisonSimulationV8Params>(value)
                    .wrap_err("invalid params for a comparison simulation")?,
            )
        }
        Some(other) => bail!(
            "unknown `mode` `{other}`, expected `exploration` or `comparison`"
        ),
        None => bail!(
            "missing `mode`, expected `exploration` or `comparison` (the mode of the project)"
        ),
    };

    Ok(params)
}

#[cfg(test)]
mod tests {
    use super::{CreateSimulationV8Params, Id, parse_params};
    use uuid::Uuid;

    #[test]
    fn examples_parse() {
        let exploration = include_str!(
            "../../../../examples/aerocloud/v8/create_simulation_exploration.json"
        );
        let comparison = include_str!(
            "../../../../examples/aerocloud/v8/create_simulation_comparison.json"
        );

        assert!(matches!(
            parse_params(exploration, None).unwrap(),
            CreateSimulationV8Params::ExplorationSimulationV8Params(_)
        ));
        assert!(matches!(
            parse_params(comparison, None).unwrap(),
            CreateSimulationV8Params::ComparisonSimulationV8Params(_)
        ));
    }

    #[test]
    fn project_id_is_overridden() {
        let id = Id(Uuid::from_u128(42));
        let params = include_str!(
            "../../../../examples/aerocloud/v8/create_simulation_comparison.json"
        );

        let CreateSimulationV8Params::ComparisonSimulationV8Params(params) =
            parse_params(params, Some(id.clone())).unwrap()
        else {
            panic!("expected comparison params");
        };

        assert_eq!(params.project_id.0, id.0);
    }

    #[test]
    fn project_id_can_be_left_out_when_overridden() {
        let params = r#"{"mode": "comparison", "name": "sim", "files": [{"id": "00000000-0000-0000-0000-000000000000"}]}"#;

        assert!(parse_params(params, None).is_err());
        assert!(parse_params(params, Some(Id(Uuid::nil()))).is_ok());
    }

    #[test]
    fn errors_name_the_mode() {
        let err = parse_params(r#"{"mode": "exploration", "name": "sim"}"#, None)
            .unwrap_err();
        assert!(format!("{err:#}").contains("exploration simulation"));

        let err = parse_params(r#"{"name": "sim"}"#, None).unwrap_err();
        assert!(err.to_string().contains("missing `mode`"));

        let err = parse_params(r#"{"mode": "nope"}"#, None).unwrap_err();
        assert!(err.to_string().contains("unknown `mode` `nope`"));
    }
}
