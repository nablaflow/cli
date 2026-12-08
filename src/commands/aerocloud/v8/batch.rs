//! `v8 batch`, see [`crate::commands::aerocloud::batch`].

use crate::{
    aerocloud::{
        types::{
            ListPageProjectsV8, PaginationOffset, ProjectStatus, ProjectV8,
            SimulationFileV8Params,
        },
        v8::V8Client,
    },
    commands::aerocloud::{
        batch::{self, Flavor, sim::Submitted},
        v8::file_submission::{FileSpec, FileSubmitter},
        workspace_label::WorkspaceLabel,
    },
    progress::ProgressFn,
};
use color_eyre::eyre::{self, WrapErr};
use futures_util::future::try_join_all;
use ratatui::{layout::Constraint, text::Line};
use simulation_params::{FilesParams, NewFile, SimulationParams};
use std::{num::NonZeroU64, path::Path};

mod simulation_detail;
mod simulation_params;

pub async fn run(
    client: &V8Client,
    workspace: WorkspaceLabel,
    submitter: &FileSubmitter,
    draft: bool,
    root_dir: Option<&Path>,
) -> eyre::Result<()> {
    let flavor = V8 {
        client: client.clone(),
        submitter: submitter.clone(),
        draft,
    };

    batch::run(flavor, workspace, root_dir).await
}

#[derive(Debug, Clone)]
struct V8 {
    client: V8Client,
    submitter: FileSubmitter,
    /// Creates drafts instead of submitting simulations.
    draft: bool,
}

impl V8 {
    /// Uploads the file, then sets up its parts as its params say.
    async fn submit_file(
        &self,
        file: &NewFile,
        progress: ProgressFn,
    ) -> eyre::Result<SimulationFileV8Params> {
        let spec = FileSpec {
            path: file.path.clone(),
            filename: file.filename.clone(),
            size: NonZeroU64::new(file.size.0).ok_or_else(|| {
                eyre::eyre!("file `{}` is empty", file.path.display())
            })?,
            unit: file.params.unit,
        };

        let uploaded = self
            .submitter
            .submit_file(&spec, progress)
            .await
            .wrap_err_with(|| {
                format!("submitting file `{}`", file.path.display())
            })?;

        Ok(SimulationFileV8Params {
            parts: file.params.part_settings(&uploaded)?,
            id: uploaded.id,
            rotation: file.params.rotation.clone(),
        })
    }
}

impl Flavor for V8 {
    type Project = ProjectV8;
    type Sim = SimulationParams;

    const TITLE: &'static str = "AeroCloud v8";

    const PROJECT_COLUMNS: &'static [(&'static str, Constraint)] = &[
        ("Name", Constraint::Fill(1)),
        ("Profile", Constraint::Length(12)),
        ("Mode", Constraint::Length(12)),
        ("Created at", Constraint::Length(40)),
    ];

    fn project_name(project: &ProjectV8) -> &str {
        &project.name
    }

    fn project_cells(project: &ProjectV8) -> Vec<String> {
        vec![
            project.name.clone(),
            project.profile.to_string(),
            project.mode.to_string(),
            format!("{}", project.created_at),
        ]
    }

    async fn fetch_projects(&self) -> eyre::Result<Vec<ProjectV8>> {
        let mut projects = vec![];
        let mut offset = PaginationOffset(0u64);

        loop {
            let ListPageProjectsV8 { items, nav } = self
                .client
                .projects_v8_list(
                    None,
                    Some(&offset),
                    Some(ProjectStatus::Active),
                )
                .await?
                .into_inner();

            projects.extend(items);

            if let Some(next_offset) = nav.next_offset {
                offset = PaginationOffset(next_offset);
            } else {
                break;
            }
        }

        Ok(projects)
    }

    async fn load_sim(&self, dir: &Path) -> eyre::Result<SimulationParams> {
        SimulationParams::from_dir(&self.client, dir).await
    }

    fn submission_outcome(&self) -> &'static str {
        if self.draft {
            "created as drafts"
        } else {
            "submitted"
        }
    }

    async fn submit_sim(
        &self,
        project: &ProjectV8,
        name: String,
        sim: SimulationParams,
        progress: ProgressFn,
    ) -> eyre::Result<Submitted> {
        // NOTE: before uploading, so that nothing is uploaded in vain.
        sim.check_mode(project)?;

        let files = match &sim.files {
            FilesParams::Existing { files } => {
                files.iter().map(|file| file.params.clone()).collect()
            }
            FilesParams::New { files } => {
                try_join_all(
                    files
                        .iter()
                        .map(|file| self.submit_file(file, progress.clone())),
                )
                .await?
            }
        };

        let sim = self
            .submitter
            .create_simulation(
                &sim.into_api_params(name, project, files)?,
                self.draft,
            )
            .await?;

        Ok(Submitted {
            id: sim.id,
            browser_url: sim.browser_url,
        })
    }

    fn detail_lines<'a>(
        project: &'a ProjectV8,
        sim: &'a SimulationParams,
        lines: &mut Vec<Line<'a>>,
    ) {
        simulation_detail::lines(project, sim, lines);
    }
}
