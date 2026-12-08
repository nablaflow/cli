use crate::{
    commands::aerocloud::batch::{Event, Flavor, sim::BatchSim},
    progress::{ProgressScope, channel_reporter},
};
use color_eyre::eyre;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

pub fn submit_batch_in_background<F: Flavor>(
    flavor: &F,
    project: &F::Project,
    mut sims: Vec<BatchSim<F::Sim>>,
    draft: bool,
    cancellation_token: &CancellationToken,
    tx: &mpsc::Sender<Event<F>>,
) {
    // Smaller simulations first, so that they get created while larger ones are still
    // uploading.
    sims.sort_by_key(BatchSim::files_size);

    let progress = channel_reporter(tx.clone(), Event::<F>::UploadProgressed);

    for sim in sims {
        let flavor = flavor.clone();
        let project = project.clone();
        let cancellation_token = cancellation_token.clone();
        let progress = progress.clone();
        let tx = tx.clone();

        tokio::spawn(async move {
            let BatchSim {
                internal_id,
                name,
                params,
                ..
            } = sim;

            // NOTE: if the simulation fails, its upload progress gets rolled back and its
            // files are removed from the total once `SimSubmitted` is received.
            let scope = ProgressScope::new(progress);

            tokio::select! {
                () = cancellation_token.cancelled() => {
                    tracing::debug!("cancellation token triggered");
                }
                res = flavor.submit_sim(&project, name, params, draft, scope.progress_fn()) => {
                    if res.is_ok() {
                        scope.commit();
                    } else {
                        drop(scope);
                    }

                    tx.send(Event::SimSubmitted { internal_id, res }).await?;
                }
            }

            Ok::<(), eyre::Report>(())
        });
    }
}
