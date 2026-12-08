use crate::{
    aerocloud::types::{Filename, Id, UploadFilename, Url},
    commands::aerocloud::batch::Flavor,
};
use bytesize::ByteSize;
use color_eyre::eyre::{self, WrapErr};
use lexical_sort::natural_lexical_cmp;
use serde::de::DeserializeOwned;
use std::{
    fmt,
    path::{Path, PathBuf},
};
use tokio::fs;
use uuid::Uuid;

#[derive(Debug, Clone, Default, serde::Deserialize, serde::Serialize)]
pub enum SubmissionState {
    #[default]
    Ready,
    Sending,
    Error(String),
    Sent {
        id: Id,
        browser_url: Url,
        /// Missing from states written before drafts could be created.
        #[serde(default)]
        draft: bool,
    },
}

impl SubmissionState {
    const FILENAME: &str = "submission_state.json";

    pub async fn from_dir_or_default(dir: &Path) -> Self {
        if let Ok(buf) = fs::read(dir.join(Self::FILENAME)).await
            && let Ok(submission_state) = serde_json::from_slice(&buf)
        {
            submission_state
        } else {
            Self::default()
        }
    }

    pub async fn write(&self, dir: &Path) -> eyre::Result<()> {
        fs::write(dir.join(Self::FILENAME), &serde_json::to_vec(self)?).await?;
        Ok(())
    }
}

/// A simulation created by a batch.
#[derive(Debug, Clone)]
pub struct Submitted {
    pub id: Id,
    pub browser_url: Url,
}

/// The params of a simulation, as each API version defines them.
pub trait SimParams: fmt::Debug + Clone + Send + Sync + 'static {
    /// Total size of the files to upload.
    fn files_size(&self) -> ByteSize;

    /// Whether the simulation has files, to upload or already uploaded.
    fn has_files(&self) -> bool;
}

/// A simulation read from a directory of the batch.
#[derive(Debug, Clone)]
pub struct BatchSim<S> {
    pub internal_id: Uuid,
    pub dir: PathBuf,
    /// The name of its directory.
    pub name: String,
    pub params: S,

    pub selected: bool,
    pub submission_state: SubmissionState,
}

impl<S: SimParams> BatchSim<S> {
    pub fn files_size(&self) -> ByteSize {
        self.params.files_size()
    }

    pub fn is_submittable(&self) -> bool {
        self.selected
            && self.params.has_files()
            && matches!(
                self.submission_state,
                SubmissionState::Ready | SubmissionState::Error(..)
            )
    }

    pub async fn reset_submission_state(&mut self) -> eyre::Result<()> {
        self.update_submission_state(SubmissionState::default())
            .await
    }

    pub async fn update_submission_state(
        &mut self,
        state: SubmissionState,
    ) -> eyre::Result<()> {
        self.submission_state = state;
        self.submission_state.write(&self.dir).await?;
        Ok(())
    }
}

/// Reads a simulation from each directory in `root_dir`, sorted by name.
pub async fn many_from_root_dir<F: Flavor>(
    flavor: &F,
    root_dir: &Path,
) -> eyre::Result<Vec<BatchSim<F::Sim>>> {
    if !fs::metadata(root_dir).await?.is_dir() {
        eyre::bail!("`{}` is not a directory", root_dir.display());
    }

    let mut sims = vec![];

    let mut dir_stream = fs::read_dir(root_dir).await.wrap_err_with(|| {
        eyre::eyre!("error listing root dir `{}`", root_dir.display())
    })?;

    while let Some(entry) = dir_stream
        .next_entry()
        .await
        .wrap_err("iterating root dir dir stream")?
    {
        let path = entry.path();

        if !path.is_dir() {
            continue;
        }

        sims.push(from_dir(flavor, &path).await.wrap_err_with(|| {
            format!(
                "failed to build simulation params from dir `{}`",
                path.display()
            )
        })?);
    }

    sims.sort_unstable_by(|a, b| natural_lexical_cmp(&a.name, &b.name));

    Ok(sims)
}

async fn from_dir<F: Flavor>(
    flavor: &F,
    dir: &Path,
) -> eyre::Result<BatchSim<F::Sim>> {
    let dir_name = dir.file_name().ok_or_else(|| {
        eyre::eyre!("no file name for path `{}`", dir.display())
    })?;
    let name = dir_name
        .to_str()
        .ok_or_else(|| {
            eyre::eyre!(
                "dir name {:?} contains invalid utf-8 characters",
                dir_name
            )
        })?
        .to_owned();

    Ok(BatchSim {
        internal_id: Uuid::new_v4(),
        dir: dir.into(),
        name,
        params: flavor.load_sim(dir).await?,
        selected: true,
        submission_state: SubmissionState::from_dir_or_default(dir).await,
    })
}

/// Reads `params.json` in `dir`, `None` when missing.
pub async fn read_params<P: DeserializeOwned>(
    dir: &Path,
) -> eyre::Result<Option<P>> {
    let path = dir.join("params.json");

    if !path.exists() {
        return Ok(None);
    }

    let buf = fs::read(&path)
        .await
        .wrap_err_with(|| format!("failed to read `{}`", path.display()))?;

    serde_json::from_slice(&buf)
        .wrap_err_with(|| format!("failed to parse `{}`", path.display()))
        .map(Some)
}

/// A geometry file to upload, and its params.
#[derive(Debug, Clone)]
pub struct GeometryFile<P> {
    pub path: PathBuf,
    pub filename: UploadFilename,
    pub size: ByteSize,
    pub params: P,
}

impl<P> GeometryFile<P> {
    /// Where its params are read from, e.g. `model.json` for `model.obj`.
    pub fn params_path(&self) -> PathBuf {
        self.path.with_extension("json")
    }
}

/// Lists the geometry files in `dir`, sorted by path, reading their params from the json file
/// with the same name, if any.
pub async fn geometry_files_in_dir<P: DeserializeOwned + Default>(
    dir: &Path,
) -> eyre::Result<Vec<GeometryFile<P>>> {
    let mut files = vec![];

    let mut dir_stream = fs::read_dir(dir)
        .await
        .wrap_err_with(|| format!("listing dir `{}`", dir.display()))?;

    while let Some(entry) = dir_stream
        .next_entry()
        .await
        .wrap_err("iterating dir stream")?
    {
        let path = entry.path();

        if path.is_dir() {
            continue;
        }

        if path.extension().and_then(|os_str| os_str.to_str()) == Some("json") {
            continue;
        }

        let filename = path.file_name().ok_or_else(|| {
            eyre::eyre!("no file name for path `{}`", path.display())
        })?;
        let filename = filename.to_str().ok_or_else(|| {
            eyre::eyre!(
                "file name {:?} contains invalid utf-8 characters",
                filename
            )
        })?;

        // Files that are not geometry (by name pattern) are skipped.
        if Filename::try_from(filename).is_err() {
            continue;
        }

        // Geometry files must also be acceptable for upload.
        let filename =
            UploadFilename::try_from(filename).wrap_err_with(|| {
                format!("file `{}` cannot be uploaded", path.display())
            })?;

        let params_path = path.with_extension("json");

        let params = if params_path.exists() {
            serde_json::from_slice(&fs::read(&params_path).await.wrap_err_with(
                || format!("failed to read `{}`", params_path.display()),
            )?)
            .wrap_err_with(|| {
                format!("failed to parse `{}`", params_path.display())
            })?
        } else {
            P::default()
        };

        let size = fs::metadata(&path)
            .await
            .map(|metadata| ByteSize::b(metadata.len()))
            .wrap_err_with(|| {
                eyre::eyre!("reading file size of `{}`", path.display())
            })?;

        files.push(GeometryFile {
            path,
            filename,
            size,
            params,
        });
    }

    files.sort_unstable_by(|a, b| a.path.cmp(&b.path));

    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::SubmissionState;

    #[test]
    fn sent_states_without_draft_still_load() {
        let state: SubmissionState = serde_json::from_str(
            r#"{"Sent":{"id":"01a25582-f6e3-78b3-a89e-3ddc8c3d7a23","browser_url":"https://example.com"}}"#,
        )
        .unwrap();

        assert!(matches!(state, SubmissionState::Sent { draft: false, .. }));
    }
}
