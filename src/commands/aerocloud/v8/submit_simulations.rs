use crate::{
    aerocloud::{fmt, new_idempotency_key, types::Id, v8::V8Client},
    args::Args,
    fmt::link,
};
use color_eyre::eyre;
use serde_json::json;

pub async fn run(args: &Args, client: &V8Client, ids: &[Id]) -> eyre::Result<()> {
    for id in ids {
        if let Err(err) = run_one(args, client, id).await {
            if args.json {
                println!(
                    "{}",
                    serde_json::to_string(&json!({
                        "error": format!("{}", err),
                        "simulation_id": id,
                    }))?
                );
            } else {
                println!("Failed to submit simulation with id {id}: {err}");
            }
        }
    }

    Ok(())
}

async fn run_one(args: &Args, client: &V8Client, id: &Id) -> eyre::Result<()> {
    let idempotency_key = new_idempotency_key();

    let sim = client
        .simulations_v8_submit(id, &idempotency_key)
        .await?
        .into_inner();

    if args.json {
        println!("{}", serde_json::to_string(&sim)?);
    } else {
        println!(
            "Submitted simulation `{}` with id {id} ({}) {}",
            sim.name,
            fmt::human_simulation_status_v8(sim.status),
            link(&sim.browser_url)
        );
    }

    Ok(())
}
