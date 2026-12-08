//! Creates files, uploading their contents, and simulations using them.
//!
//! Each file goes through: create -> upload parts -> finalise -> wait for preprocessing.
//!
//! Parts upload in parallel through [`Uploader`]'s lanes. The first attempt of each part uses
//! the url returned on create, retries fetch fresh ones.

use crate::{
    aerocloud::{
        ResponseValue, Workspace, new_idempotency_key, retry_failure,
        types::{
            CreateFileV8Params, CreateSimulationV8Params, FileStatusV8,
            FileUnitV8, FileUploadV8PendingPartsItem, FileV8, Id, SimulationV8,
            UploadFilename,
        },
        v8::V8Client,
    },
    args::Args,
    config::Config,
    http,
    progress::ProgressFn,
    retry::{Failure, Policy, retry},
    upload::Uploader,
};
use bytesize::ByteSize;
use chrono::Utc;
use color_eyre::eyre::{self, WrapErr, bail};
use std::{num::NonZeroU64, path::PathBuf, sync::Arc, time::Duration};
use tokio::{sync::Semaphore, task::JoinSet, time::Instant};

const API_RETRY_POLICY: Policy = Policy {
    max_attempts: 5,
    in_progress_budget: Duration::from_mins(10),
};

/// Urls expiring sooner than this are not worth starting an upload with.
const URL_EXPIRY_MARGIN: Duration = Duration::from_mins(5);

/// Preprocessing usually takes a few seconds: poll often at first, then back off.
const PREPROCESSING_FAST_POLL_INTERVAL: Duration = Duration::from_secs(1);
const PREPROCESSING_FAST_POLL_PERIOD: Duration = Duration::from_secs(10);
const PREPROCESSING_SLOW_POLL_INTERVAL: Duration = Duration::from_secs(5);
const PREPROCESSING_TIMEOUT: Duration = Duration::from_mins(30);

/// How many times preprocessing is started again after failing with a retryable error.
const PREPROCESSING_MAX_RETRIES: u32 = 3;

#[derive(Debug, Clone)]
pub struct FileSpec {
    pub path: PathBuf,
    pub filename: UploadFilename,
    pub size: NonZeroU64,
    pub unit: FileUnitV8,
}

#[derive(Debug, Clone)]
pub struct FileSubmitter {
    api: V8Client,
    uploader: Uploader,
    api_permits: Arc<Semaphore>,
}

impl FileSubmitter {
    pub fn new(
        args: &Args,
        config: &Config,
        workspace: Workspace,
    ) -> eyre::Result<Self> {
        Ok(Self {
            api: V8Client::new(
                http::build_aerocloud_client(config, args)
                    .wrap_err("building api client")?,
                workspace,
            ),
            uploader: Uploader::new(
                http::build_file_upload_client(args)
                    .wrap_err("building file upload client")?,
                args.file_upload_concurrency,
                args.large_file_upload_concurrency,
                args.large_file_threshold,
            ),
            api_permits: Arc::new(Semaphore::new(
                args.api_request_concurrency.get(),
            )),
        })
    }

    /// Creates the file, uploads it, finalises it and waits for its parts to be found.
    pub async fn submit_file(
        &self,
        spec: &FileSpec,
        progress: ProgressFn,
    ) -> eyre::Result<FileV8> {
        let params = CreateFileV8Params {
            name: spec.filename.clone(),
            size: spec.size,
            unit: spec.unit,
        };
        let idempotency_key = new_idempotency_key();

        let file = retry("creating file", API_RETRY_POLICY, || async {
            let _permit = self.api_permits.acquire().await?;

            self.api
                .files_v8_create(&idempotency_key, &params)
                .await
                .map(ResponseValue::into_inner)
                .map_err(retry_failure)
        })
        .await?;

        tracing::debug!("file created with id {}", file.id);

        self.upload_parts(spec, &file, &progress)
            .await
            .wrap_err("uploading file")?;

        self.finalise(&file.id).await?;

        self.wait_for_preprocessing(&file.id).await
    }

    /// Creates a simulation, a draft when `draft`, otherwise submitted.
    pub async fn create_simulation(
        &self,
        params: &CreateSimulationV8Params,
        draft: bool,
    ) -> eyre::Result<SimulationV8> {
        let idempotency_key = new_idempotency_key();

        retry("creating simulation", API_RETRY_POLICY, || async {
            let _permit = self.api_permits.acquire().await?;

            if draft {
                self.api
                    .simulations_v8_create_draft(&idempotency_key, params)
                    .await
            } else {
                self.api
                    .simulations_v8_create(&idempotency_key, params)
                    .await
            }
            .map(ResponseValue::into_inner)
            .map_err(retry_failure)
        })
        .await
    }

    async fn upload_parts(
        &self,
        spec: &FileSpec,
        file: &FileV8,
        progress: &ProgressFn,
    ) -> eyre::Result<()> {
        let Some(upload) = &file.upload else {
            bail!(
                "no upload returned for file `{}` (status: {})",
                file.id,
                file.status
            );
        };

        let fresh_until = upload.expires_at
            - chrono::Duration::from_std(URL_EXPIRY_MARGIN)
                .expect("margin fits in chrono::Duration");

        let mut set = JoinSet::new();

        for part in &upload.pending_parts {
            let this = self.clone();
            let file_id = file.id.clone();
            let path = spec.path.clone();
            let progress = progress.clone();
            let &FileUploadV8PendingPartsItem {
                number,
                offset,
                length,
                ..
            } = part;
            let mut initial_url =
                (Utc::now() < fresh_until).then(|| part.url.0.clone());

            set.spawn(async move {
                let (this, file_id) = (&this, &file_id);

                this.uploader
                    .upload_range(
                        &path,
                        offset,
                        ByteSize::b(length.get()),
                        move || {
                            let initial_url = initial_url.take();

                            async move {
                                match initial_url {
                                    Some(url) => Ok(Some(url)),
                                    None => {
                                        this.fetch_part_url(file_id, number).await
                                    }
                                }
                            }
                        },
                        &progress,
                    )
                    .await
                    .wrap_err_with(|| format!("uploading part {number}"))
            });
        }

        // NOTE: returning early drops the set, aborting uploads still in progress.
        while let Some(res) = set.join_next().await {
            res.wrap_err("upload task failed")??;
        }

        Ok(())
    }

    /// Fetches a fresh url for the part, `None` once the part no longer needs uploading.
    async fn fetch_part_url(
        &self,
        file_id: &Id,
        number: NonZeroU64,
    ) -> Result<Option<String>, Failure> {
        let file = {
            let _permit = self.api_permits.acquire().await?;

            self.api
                .files_v8_get(file_id)
                .await
                .map_err(retry_failure)?
                .into_inner()
        };

        Ok(file.upload.and_then(|upload| {
            upload
                .pending_parts
                .into_iter()
                .find(|part| part.number == number)
                .map(|part| part.url.0)
        }))
    }

    async fn finalise(&self, file_id: &Id) -> eyre::Result<FileV8> {
        let idempotency_key = new_idempotency_key();

        retry("finalising file", API_RETRY_POLICY, || async {
            let _permit = self.api_permits.acquire().await?;

            self.api
                .files_v8_finalise(file_id, &idempotency_key)
                .await
                .map(ResponseValue::into_inner)
                .map_err(retry_failure)
        })
        .await
    }

    /// Polls the file until it's `done`, finalising it again on retryable errors.
    async fn wait_for_preprocessing(&self, file_id: &Id) -> eyre::Result<FileV8> {
        let started_at = Instant::now();
        // NOTE: restarts with each retry, which starts preprocessing over.
        let mut preprocessing_since = started_at;
        let mut retries = 0;

        loop {
            let file = retry("fetching file", API_RETRY_POLICY, || async {
                self.api
                    .files_v8_get(file_id)
                    .await
                    .map(ResponseValue::into_inner)
                    .map_err(retry_failure)
            })
            .await?;

            match (file.status, &file.error) {
                (FileStatusV8::Done, _) => return Ok(file),
                (FileStatusV8::Error, Some(error))
                    if error.retryable && retries < PREPROCESSING_MAX_RETRIES =>
                {
                    retries += 1;
                    tracing::warn!(
                        "preprocessing file `{file_id}` failed, retrying ({retries}/{PREPROCESSING_MAX_RETRIES}): {}",
                        error.message
                    );

                    self.finalise(file_id).await?;
                    preprocessing_since = Instant::now();
                }
                (FileStatusV8::Error, Some(error)) => {
                    bail!(
                        "preprocessing file `{file_id}` failed: {}",
                        error.message
                    );
                }
                (FileStatusV8::Error, None) => {
                    bail!("preprocessing file `{file_id}` failed");
                }
                (FileStatusV8::Uploading | FileStatusV8::Preprocessing, _) => {
                    tracing::debug!(
                        "file `{file_id}` is still {}, waiting...",
                        file.status
                    );
                }
            }

            if started_at.elapsed() >= PREPROCESSING_TIMEOUT {
                bail!(
                    "file `{file_id}` is still {} after {PREPROCESSING_TIMEOUT:?}",
                    file.status
                );
            }

            tokio::time::sleep(poll_interval(preprocessing_since.elapsed()))
                .await;
        }
    }
}

/// How long to wait before polling again a file preprocessing for `elapsed`.
fn poll_interval(elapsed: Duration) -> Duration {
    if elapsed < PREPROCESSING_FAST_POLL_PERIOD {
        PREPROCESSING_FAST_POLL_INTERVAL
    } else {
        PREPROCESSING_SLOW_POLL_INTERVAL
    }
}

#[cfg(test)]
mod tests {
    use super::poll_interval;
    use std::time::Duration;

    #[test]
    fn polls_every_second_for_10s_then_every_5s() {
        let secs = |s| Duration::from_secs(s);

        assert_eq!(poll_interval(secs(0)), secs(1));
        assert_eq!(poll_interval(Duration::from_millis(9_999)), secs(1));
        assert_eq!(poll_interval(secs(10)), secs(5));
        assert_eq!(poll_interval(secs(600)), secs(5));
    }
}
