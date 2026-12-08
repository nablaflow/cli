use crate::{
    aerocloud::{
        types::{
            BoundaryLayerTreatmentV8, BoundaryOffsetV8, BoundarySetupV8,
            BoundaryV8, ComparisonSimulationV8Params,
            ComparisonSimulationV8ParamsMode, CreateSimulationV8Params,
            DarcyCoeff, ExplorationSimulationV8Params,
            ExplorationSimulationV8ParamsMode, FileUnitV8, FileV8,
            FlowMonitorType, FluidDirV8, FluidDirsV8, FluidSpeed, FluidV8,
            ForchheimerCoef, Id, PartSettingsV8, PartSettingsV8Type, ProjectV8,
            ProjectV8Mode, QuaternionV8, RotationModel, SimulationFileV8Params,
            SimulationMetadataV8, SimulationQualityV8, SymmetryV8,
        },
        v8::V8Client,
    },
    commands::aerocloud::batch::sim::{self, GeometryFile, SimParams},
};
use bytesize::ByteSize;
use color_eyre::eyre::{self, WrapErr, bail};
use itertools::Itertools;
use std::{collections::BTreeMap, path::Path};

/// `params.json` of a simulation: the params of `v8 create-simulation`, without `mode`, `name`
/// and `project_id`, which come from the project and the directory.
///
/// `files` lists files already uploaded, otherwise the geometry files of the directory are
/// uploaded.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimulationV8ParamsFromJson {
    pub quality: Option<SimulationQualityV8>,
    pub fluid: Option<FluidV8>,
    pub fluid_speed: Option<FluidSpeed>,
    pub fluid_dirs: Option<FluidDirsV8>,
    pub boundary: Option<BoundaryV8>,
    pub boundary_layer_treatment: Option<BoundaryLayerTreatmentV8>,
    pub symmetry: Option<SymmetryV8>,
    pub boundary_offset: Option<BoundaryOffsetV8>,
    pub metadata: Option<SimulationMetadataV8>,
    pub files: Option<Vec<SimulationFileV8Params>>,
}

impl SimulationV8ParamsFromJson {
    pub fn quality(&self) -> SimulationQualityV8 {
        self.quality.unwrap_or(SimulationQualityV8::Basic)
    }

    pub fn fluid(&self) -> FluidV8 {
        self.fluid.unwrap_or(FluidV8::Air)
    }

    pub fn fluid_speed(&self) -> FluidSpeed {
        self.fluid_speed.clone().unwrap_or(FluidSpeed(10.0))
    }

    pub fn fluid_dirs(&self) -> FluidDirsV8 {
        self.fluid_dirs.clone().unwrap_or_else(|| {
            FluidDirsV8(vec![FluidDirV8 {
                yaw: 0.0,
                pitch: 0.0,
            }])
        })
    }

    /// The fields set that a project in `mode` refuses.
    fn refused_fields(&self, mode: ProjectV8Mode) -> Vec<&'static str> {
        let fields = match mode {
            ProjectV8Mode::Comparison => vec![
                ("quality", self.quality.is_some()),
                ("fluid", self.fluid.is_some()),
                ("fluid_speed", self.fluid_speed.is_some()),
                ("fluid_dirs", self.fluid_dirs.is_some()),
                ("boundary", self.boundary.is_some()),
                (
                    "boundary_layer_treatment",
                    self.boundary_layer_treatment.is_some(),
                ),
                ("symmetry", self.symmetry.is_some()),
            ],
            ProjectV8Mode::Exploration => {
                vec![("boundary_offset", self.boundary_offset.is_some())]
            }
        };

        fields
            .into_iter()
            .filter_map(|(name, is_set)| is_set.then_some(name))
            .collect()
    }
}

/// The json file next to a geometry file, e.g. `model.json` for `model.obj`.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileV8ParamsFromJson {
    #[serde(default = "default_file_unit")]
    pub unit: FileUnitV8,

    #[serde(default)]
    pub rotation: Option<QuaternionV8>,

    /// By part name, as found in the file.
    #[serde(default)]
    pub parts: BTreeMap<String, PartV8ParamsFromJson>,
}

const fn default_file_unit() -> FileUnitV8 {
    FileUnitV8::M
}

impl Default for FileV8ParamsFromJson {
    fn default() -> Self {
        Self {
            unit: default_file_unit(),
            rotation: None,
            parts: BTreeMap::new(),
        }
    }
}

impl FileV8ParamsFromJson {
    fn ensure_is_valid(&self) -> eyre::Result<()> {
        for (name, part) in &self.parts {
            part.ensure_is_valid().wrap_err_with(|| {
                format!("invalid settings for part `{name}`")
            })?;
        }

        Ok(())
    }

    /// Settings for the parts of `file`, matched by name. A name matching more than one part
    /// applies to each of them.
    pub fn part_settings(
        &self,
        file: &FileV8,
    ) -> eyre::Result<Vec<PartSettingsV8>> {
        let mut settings = vec![];

        for (name, part) in &self.parts {
            let len = settings.len();

            settings.extend(
                file.parts
                    .iter()
                    .filter(|file_part| file_part.name == *name)
                    .map(|file_part| part.settings(file_part.id.clone())),
            );

            if settings.len() == len {
                bail!(
                    "part `{name}` not found in file `{}`, its parts are: {}",
                    file.name.as_str(),
                    file.parts
                        .iter()
                        .map(|part| format!("`{}`", part.name))
                        .join(", ")
                );
            }
        }

        Ok(settings)
    }
}

/// [`PartSettingsV8`] without the id of the part, which is only known once uploaded.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartV8ParamsFromJson {
    #[serde(default, rename = "type")]
    pub type_: PartSettingsV8Type,
    #[serde(default)]
    pub rolling: bool,
    #[serde(default)]
    pub refined: bool,
    #[serde(default)]
    pub rotation_model: Option<RotationModel>,
    #[serde(default)]
    pub darcy_coeff: Option<DarcyCoeff>,
    #[serde(default)]
    pub forchheimer_coeff: Option<ForchheimerCoef>,
    #[serde(default)]
    pub flow_monitor_type: Option<FlowMonitorType>,
}

impl PartV8ParamsFromJson {
    fn ensure_is_valid(&self) -> eyre::Result<()> {
        match self.type_ {
            PartSettingsV8Type::Porous => {
                if self.darcy_coeff.is_none() {
                    bail!("a porous part needs `darcy_coeff`");
                }

                if self.forchheimer_coeff.is_none() {
                    bail!("a porous part needs `forchheimer_coeff`");
                }
            }
            PartSettingsV8Type::FlowMonitor => {
                if self.flow_monitor_type.is_none() {
                    bail!("a flow monitor needs `flow_monitor_type`");
                }
            }
            PartSettingsV8Type::Normal => {}
        }

        if self.rolling && self.rotation_model.is_none() {
            bail!("a rolling part needs `rotation_model`");
        }

        Ok(())
    }

    fn settings(&self, id: Id) -> PartSettingsV8 {
        let Self {
            type_,
            rolling,
            refined,
            rotation_model,
            darcy_coeff,
            forchheimer_coeff,
            flow_monitor_type,
        } = self.clone();

        PartSettingsV8 {
            darcy_coeff,
            flow_monitor_type,
            forchheimer_coeff,
            id,
            refined,
            rolling,
            rotation_model,
            type_,
        }
    }
}

impl From<&PartSettingsV8> for PartV8ParamsFromJson {
    fn from(settings: &PartSettingsV8) -> Self {
        let PartSettingsV8 {
            darcy_coeff,
            flow_monitor_type,
            forchheimer_coeff,
            id: _,
            refined,
            rolling,
            rotation_model,
            type_,
        } = settings.clone();

        Self {
            type_,
            rolling,
            refined,
            rotation_model,
            darcy_coeff,
            forchheimer_coeff,
            flow_monitor_type,
        }
    }
}

pub type NewFile = GeometryFile<FileV8ParamsFromJson>;

/// A file already uploaded, and how the simulation uses it.
#[derive(Debug, Clone)]
pub struct ExistingFile {
    pub file: FileV8,
    pub params: SimulationFileV8Params,
}

#[derive(Debug, Clone)]
pub enum FilesParams {
    New { files: Vec<NewFile> },
    Existing { files: Vec<ExistingFile> },
}

impl FilesParams {
    async fn from_dir(dir: &Path) -> eyre::Result<Self> {
        let files: Vec<NewFile> = sim::geometry_files_in_dir(dir).await?;

        for file in &files {
            if file.size.0 == 0 {
                bail!("file `{}` is empty", file.path.display());
            }

            file.params.ensure_is_valid().wrap_err_with(|| {
                format!(
                    "validating file params from `{}`",
                    file.params_path().display()
                )
            })?;
        }

        Ok(Self::New { files })
    }

    async fn from_existing(
        client: &V8Client,
        files: Vec<SimulationFileV8Params>,
    ) -> eyre::Result<Self> {
        let mut existing = Vec::with_capacity(files.len());

        for params in files {
            for part in &params.parts {
                PartV8ParamsFromJson::from(part)
                    .ensure_is_valid()
                    .wrap_err_with(|| {
                        format!(
                            "invalid settings for part {} of file {}",
                            part.id, params.id
                        )
                    })?;
            }

            let file = client
                .files_v8_get(&params.id)
                .await
                .wrap_err_with(|| format!("fetching file {}", params.id))?
                .into_inner();

            existing.push(ExistingFile { file, params });
        }

        Ok(Self::Existing { files: existing })
    }
}

/// Whether a comparison project has a ground or a ceiling, `None` when unknown.
pub fn project_has_boundary(project: &ProjectV8) -> Option<bool> {
    let boundary = project.comparison_settings.as_ref()?.boundary.as_ref()?;

    Some(!matches!(boundary, BoundarySetupV8::BoundaryNoneV8(_)))
}

#[derive(Debug, Clone)]
pub struct SimulationParams {
    pub params: SimulationV8ParamsFromJson,
    pub files: FilesParams,
}

impl SimParams for SimulationParams {
    fn files_size(&self) -> ByteSize {
        let FilesParams::New { files } = &self.files else {
            return ByteSize::default();
        };

        files
            .iter()
            .fold(ByteSize::default(), |acc, file| acc + file.size)
    }

    fn has_files(&self) -> bool {
        match &self.files {
            FilesParams::New { files } => !files.is_empty(),
            FilesParams::Existing { files } => !files.is_empty(),
        }
    }
}

impl SimulationParams {
    pub async fn from_dir(client: &V8Client, dir: &Path) -> eyre::Result<Self> {
        let mut params: SimulationV8ParamsFromJson =
            sim::read_params(dir).await?.unwrap_or_default();

        let files = if let Some(files) = params.files.take() {
            FilesParams::from_existing(client, files).await?
        } else {
            FilesParams::from_dir(dir).await?
        };

        Ok(Self { params, files })
    }

    /// Fails when the params do not fit the mode of `project`, with an error on two lines: what
    /// is wrong and how to fix it.
    pub fn check_mode(&self, project: &ProjectV8) -> eyre::Result<()> {
        let fields = self.params.refused_fields(project.mode);

        if fields.is_empty() {
            if self.params.boundary_offset.is_some()
                && project_has_boundary(project) == Some(false)
            {
                bail!(
                    "project `{}` has no ground or ceiling.\nRemove `boundary_offset` from `params.json`.",
                    project.name
                );
            }

            return Ok(());
        }

        let fields = fields.iter().map(|field| format!("`{field}`")).join(", ");

        match project.mode {
            ProjectV8Mode::Comparison => bail!(
                "project `{}` is in comparison mode, its settings apply to every simulation.\nRemove {fields} from `params.json`.",
                project.name
            ),
            ProjectV8Mode::Exploration => bail!(
                "project `{}` is in exploration mode.\nRemove {fields} from `params.json`, and set the offset in `boundary` instead.",
                project.name
            ),
        }
    }

    pub fn into_api_params(
        self,
        name: String,
        project: &ProjectV8,
        files: Vec<SimulationFileV8Params>,
    ) -> eyre::Result<CreateSimulationV8Params> {
        self.check_mode(project)?;

        let project_id = project.id.clone();

        Ok(match project.mode {
            ProjectV8Mode::Exploration => {
                CreateSimulationV8Params::ExplorationSimulationV8Params(
                    ExplorationSimulationV8Params {
                        quality: self.params.quality(),
                        fluid: self.params.fluid(),
                        fluid_speed: self.params.fluid_speed(),
                        fluid_dirs: self.params.fluid_dirs(),
                        boundary: self.params.boundary,
                        boundary_layer_treatment: self
                            .params
                            .boundary_layer_treatment,
                        symmetry: self.params.symmetry,
                        metadata: self.params.metadata,
                        files,
                        mode: ExplorationSimulationV8ParamsMode::Exploration,
                        name,
                        project_id,
                    },
                )
            }
            ProjectV8Mode::Comparison => {
                CreateSimulationV8Params::ComparisonSimulationV8Params(
                    ComparisonSimulationV8Params {
                        boundary_offset: self.params.boundary_offset,
                        metadata: self.params.metadata,
                        files,
                        mode: ComparisonSimulationV8ParamsMode::Comparison,
                        name,
                        project_id,
                    },
                )
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use uuid::Uuid;

    fn project(mode: ProjectV8Mode) -> ProjectV8 {
        project_with(mode, json!(null))
    }

    fn project_with(
        mode: ProjectV8Mode,
        comparison_settings: serde_json::Value,
    ) -> ProjectV8 {
        let mut project = json!({
            "id": Uuid::nil(),
            "name": "project",
            "browser_url": "https://example.com",
            "status": "active",
            "version": "8.0",
            "profile": "generic",
            "mode": mode,
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z",
        });

        if !comparison_settings.is_null() {
            project["comparison_settings"] = comparison_settings;
        }

        serde_json::from_value(project).unwrap()
    }

    fn sim(params: serde_json::Value) -> SimulationParams {
        SimulationParams {
            params: serde_json::from_value(params).unwrap(),
            files: FilesParams::New { files: vec![] },
        }
    }

    fn file(parts: &[&str]) -> FileV8 {
        serde_json::from_value(json!({
            "id": Uuid::nil(),
            "name": "model.obj",
            "status": "done",
            "parts": parts
                .iter()
                .enumerate()
                .map(|(i, name)| json!({"id": Uuid::from_u128(i as u128 + 1), "name": name}))
                .collect::<Vec<_>>(),
            "unused": true,
            "simulation_ids": [],
            "expires_at": null,
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z",
        }))
        .unwrap()
    }

    #[test]
    fn exploration_gets_defaults() {
        let params = sim(json!({"metadata": {"rider": "jane"}}))
            .into_api_params(
                "sim".into(),
                &project(ProjectV8Mode::Exploration),
                vec![],
            )
            .unwrap();

        let CreateSimulationV8Params::ExplorationSimulationV8Params(params) =
            params
        else {
            panic!("expected exploration params");
        };

        assert_eq!(params.name, "sim");
        assert_eq!(params.quality, SimulationQualityV8::Basic);
        assert_eq!(params.fluid, FluidV8::Air);
        assert!((params.fluid_speed.0 - 10.0).abs() < f64::EPSILON);
        assert_eq!(params.fluid_dirs.len(), 1);
        assert!(params.boundary.is_none());
        assert!(params.metadata.is_some());
    }

    #[test]
    fn comparison_refuses_settings() {
        let comparison = project(ProjectV8Mode::Comparison);

        let err = sim(json!({"quality": "pro", "fluid_speed": 20.0}))
            .check_mode(&comparison)
            .unwrap_err();
        assert!(
            err.to_string().contains("`quality`, `fluid_speed`"),
            "{err}"
        );

        let params = sim(json!({"boundary_offset": 0.1}))
            .into_api_params("sim".into(), &comparison, vec![])
            .unwrap();
        assert!(matches!(
            params,
            CreateSimulationV8Params::ComparisonSimulationV8Params(
                ComparisonSimulationV8Params {
                    boundary_offset: Some(_),
                    ..
                }
            )
        ));
    }

    #[test]
    fn comparison_without_boundary_refuses_boundary_offset() {
        let settings = |boundary: serde_json::Value| {
            json!({
                "fluid_speed": 30.0,
                "fluid_dirs": [{"yaw": 0.0, "pitch": 0.0}],
                "boundary": boundary,
            })
        };
        let sim = sim(json!({"boundary_offset": 0.1}));

        let err = sim
            .check_mode(&project_with(
                ProjectV8Mode::Comparison,
                settings(json!({"type": "none"})),
            ))
            .unwrap_err();
        assert!(err.to_string().contains("no ground or ceiling"), "{err}");

        sim.check_mode(&project_with(
            ProjectV8Mode::Comparison,
            settings(json!({"type": "ceiling", "condition": "slip"})),
        ))
        .unwrap();
    }

    #[test]
    fn exploration_refuses_boundary_offset() {
        let err = sim(json!({"boundary_offset": 0.1}))
            .check_mode(&project(ProjectV8Mode::Exploration))
            .unwrap_err();
        assert!(err.to_string().contains("`boundary_offset`"), "{err}");
    }

    #[test]
    fn unknown_fields_are_refused() {
        assert!(
            serde_json::from_value::<SimulationV8ParamsFromJson>(
                json!({"fluid_sped": 10.0})
            )
            .is_err()
        );
    }

    #[test]
    fn parts_are_matched_by_name() {
        let params: FileV8ParamsFromJson = serde_json::from_value(json!({
            "parts": {
                "wheel": {"rolling": true, "rotation_model": "RW"},
                "mesh": {"type": "porous", "darcy_coeff": 1.0, "forchheimer_coeff": 2.0},
            }
        }))
        .unwrap();
        params.ensure_is_valid().unwrap();

        let settings = params
            .part_settings(&file(&["wheel", "body", "mesh", "wheel"]))
            .unwrap();
        let ids: Vec<u128> =
            settings.iter().map(|part| part.id.0.as_u128()).collect();

        // NOTE: sorted by part name, each name matching every part with it.
        assert_eq!(ids, vec![3, 1, 4]);
        assert_eq!(settings[0].type_, PartSettingsV8Type::Porous);
        assert!(settings[1].rolling);

        let err = params.part_settings(&file(&["body"])).unwrap_err();
        assert!(err.to_string().contains("part `mesh` not found"), "{err}");
    }

    #[test]
    fn invalid_parts_are_refused() {
        let params: FileV8ParamsFromJson = serde_json::from_value(json!({
            "parts": {"mesh": {"type": "porous", "darcy_coeff": 1.0}}
        }))
        .unwrap();
        let err = params.ensure_is_valid().unwrap_err();
        assert!(format!("{err:#}").contains("forchheimer_coeff"), "{err:#}");

        let params: FileV8ParamsFromJson = serde_json::from_value(json!({
            "parts": {"probe": {"type": "flow_monitor"}}
        }))
        .unwrap();
        assert!(params.ensure_is_valid().is_err());

        let params: FileV8ParamsFromJson = serde_json::from_value(json!({
            "parts": {"wheel": {"rolling": true}}
        }))
        .unwrap();
        let err = params.ensure_is_valid().unwrap_err();
        assert!(format!("{err:#}").contains("rotation_model"), "{err:#}");

        // NOTE: the API clears it on parts not rolling.
        let params: FileV8ParamsFromJson = serde_json::from_value(json!({
            "parts": {"wheel": {"rotation_model": "RW"}}
        }))
        .unwrap();
        params.ensure_is_valid().unwrap();
    }
}
