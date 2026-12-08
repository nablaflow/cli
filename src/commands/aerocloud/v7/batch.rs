//! `v7 batch`, see [`crate::commands::aerocloud::batch`].

use crate::{
    aerocloud::{
        types::{ListPageProjectsV7, PaginationOffset, ProjectStatus, ProjectV7},
        v7::V7Client,
    },
    commands::aerocloud::{
        batch::{self, Flavor, sim::Submitted},
        v7::model_submission::{FileSpec, ModelSpec, ModelSubmitter},
        workspace_label::WorkspaceLabel,
    },
    progress::ProgressFn,
};
use color_eyre::eyre;
use ratatui::{layout::Constraint, text::Line};
use simulation_params::{ModelParams, SimulationParams};
use std::path::Path;

mod simulation_detail;
mod simulation_params;

pub async fn run(
    client: &V7Client,
    workspace: WorkspaceLabel,
    submitter: &ModelSubmitter,
    root_dir: Option<&Path>,
) -> eyre::Result<()> {
    let flavor = V7 {
        client: client.clone(),
        submitter: submitter.clone(),
    };

    batch::run(flavor, workspace, root_dir).await
}

#[derive(Debug, Clone)]
struct V7 {
    client: V7Client,
    submitter: ModelSubmitter,
}

impl Flavor for V7 {
    type Project = ProjectV7;
    type Sim = SimulationParams;

    const TITLE: &'static str = "AeroCloud v7";

    const PROJECT_COLUMNS: &'static [(&'static str, Constraint)] = &[
        ("Name", Constraint::Fill(1)),
        ("Created at", Constraint::Length(40)),
    ];

    fn project_name(project: &ProjectV7) -> &str {
        &project.name
    }

    fn project_cells(project: &ProjectV7) -> Vec<String> {
        vec![project.name.clone(), format!("{}", project.created_at)]
    }

    async fn fetch_projects(&self) -> eyre::Result<Vec<ProjectV7>> {
        let mut projects = vec![];
        let mut offset = PaginationOffset(0u64);

        loop {
            let ListPageProjectsV7 { items, nav } = self
                .client
                .projects_v7_list(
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

    async fn submit_sim(
        &self,
        project: &ProjectV7,
        name: String,
        sim: SimulationParams,
        _draft: bool,
        progress: ProgressFn,
    ) -> eyre::Result<Submitted> {
        let model_id = match &sim.model_params {
            ModelParams::Existing { model } => model.id.clone(),
            ModelParams::New { files } => {
                let spec = ModelSpec {
                    params: sim.api_create_model_params(&name)?,
                    files: files
                        .iter()
                        .map(|file| FileSpec {
                            path: file.path.clone(),
                            filename: file.filename.clone(),
                            size: file.size,
                            parts: file
                                .params
                                .parts
                                .iter()
                                .map(|(name, params)| {
                                    (name.clone(), params.clone())
                                })
                                .collect(),
                        })
                        .collect(),
                };

                self.submitter.submit_model(spec, progress).await?
            }
        };

        let sim = self
            .submitter
            .create_simulation(&sim.into_api_params(
                name,
                model_id,
                project.id.clone(),
            ))
            .await?;

        Ok(Submitted {
            id: sim.id,
            browser_url: sim.browser_url,
        })
    }

    fn detail_lines<'a>(
        _project: &'a ProjectV7,
        sim: &'a SimulationParams,
        lines: &mut Vec<Line<'a>>,
    ) {
        simulation_detail::lines(sim, lines);
    }
}
