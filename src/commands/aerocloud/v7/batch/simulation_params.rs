use crate::{
    aerocloud::{
        extra_types::{CreateSimulationV7ParamsFromJson, FileV7ParamsFromJson},
        types::{
            CreateModelV7Params, CreateModelV7ParamsFilesItem,
            CreateSimulationV7Params, Id, ModelV7,
        },
        v7::V7Client,
    },
    commands::aerocloud::batch::sim::{self, GeometryFile, SimParams},
};
use bytesize::ByteSize;
use color_eyre::eyre::{self, WrapErr};
use std::path::Path;

pub type FileParams = GeometryFile<FileV7ParamsFromJson>;

#[derive(Debug, Clone)]
pub enum ModelParams {
    New { files: Vec<FileParams> },
    Existing { model: ModelV7 },
}

impl ModelParams {
    async fn from_dir(dir: &Path) -> eyre::Result<Self> {
        let files: Vec<FileParams> = sim::geometry_files_in_dir(dir).await?;

        for file in &files {
            file.params.ensure_is_valid().wrap_err_with(|| {
                eyre::eyre!(
                    "validating file params from `{}`",
                    file.params_path().display()
                )
            })?;
        }

        Ok(Self::New { files })
    }

    async fn from_existing(client: &V7Client, id: &Id) -> eyre::Result<Self> {
        let model = client
            .models_v7_get(id)
            .await
            .wrap_err_with(|| format!("fetching reusable model {id}"))?
            .into_inner();

        Ok(Self::Existing { model })
    }
}

#[derive(Debug, Clone)]
pub struct SimulationParams {
    pub params: CreateSimulationV7ParamsFromJson,
    pub model_params: ModelParams,
}

impl SimParams for SimulationParams {
    fn files_size(&self) -> ByteSize {
        let ModelParams::New { files } = &self.model_params else {
            return ByteSize::default();
        };

        files
            .iter()
            .fold(ByteSize::default(), |acc, file| acc + file.size)
    }

    fn has_files(&self) -> bool {
        match &self.model_params {
            ModelParams::New { files } => !files.is_empty(),
            ModelParams::Existing { .. } => true,
        }
    }
}

impl SimulationParams {
    pub async fn from_dir(client: &V7Client, dir: &Path) -> eyre::Result<Self> {
        let params: CreateSimulationV7ParamsFromJson =
            sim::read_params(dir).await?.unwrap_or_default();

        let model_params = if let Some(model_id) = &params.model_id {
            ModelParams::from_existing(client, model_id).await?
        } else {
            ModelParams::from_dir(dir).await?
        };

        Ok(Self {
            params,
            model_params,
        })
    }

    pub fn api_create_model_params(
        &self,
        name: &str,
    ) -> eyre::Result<CreateModelV7Params> {
        let ModelParams::New { files } = &self.model_params else {
            eyre::bail!("simulation does not define a new model");
        };

        Ok(CreateModelV7Params {
            name: name
                .try_into()
                .wrap_err_with(|| format!("invalid model name `{name}`"))?,
            reusable: false,
            files: files
                .iter()
                .map(|file| CreateModelV7ParamsFilesItem {
                    name: file.filename.clone(),
                    rotation: file.params.rotation.clone(),
                    unit: file.params.unit,
                })
                .collect(),
        })
    }

    pub fn into_api_params(
        self,
        name: String,
        model_id: Id,
        project_id: Id,
    ) -> CreateSimulationV7Params {
        let CreateSimulationV7ParamsFromJson {
            boundary_layer_treatment,
            ceiling,
            fluid,
            fluid_speed,
            ground_offset,
            has_ground,
            is_ground_moving,
            quality,
            revision,
            yaw_angles,
            assistant,
            symmetry,
            has_tyre_plinth,
            ..
        } = self.params;

        CreateSimulationV7Params {
            assistant,
            boundary_layer_treatment,
            ceiling,
            fluid,
            fluid_speed,
            ground_offset,
            has_ground,
            is_ground_moving,
            model_id,
            name,
            project_id,
            quality,
            revision,
            symmetry: Some(symmetry),
            yaw_angles,
            has_tyre_plinth,
        }
    }
}
