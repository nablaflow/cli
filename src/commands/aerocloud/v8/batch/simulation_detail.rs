//! The params of a v8 simulation, in the detail pane.

use crate::{
    aerocloud::{
        fmt,
        types::{
            BoundaryLayerTreatmentV8, FileStatusV8, FluidDirsV8, FluidV8,
            PartSettingsV8Type, ProjectV8, ProjectV8Mode, QuaternionV8,
            SimulationMetadataV8, SimulationQualityV8, SymmetryV8,
        },
    },
    commands::aerocloud::{
        batch::{
            STYLE_ACCENT, STYLE_BOLD, STYLE_DIMMED, STYLE_ERROR, STYLE_WARNING,
            bool_to_human,
        },
        v8::batch::simulation_params::{
            ExistingFile, FilesParams, NewFile, PartV8ParamsFromJson,
            SimulationParams, project_has_boundary,
        },
    },
};
use itertools::Itertools;
use ratatui::text::{Line, Span};

pub fn lines<'a>(
    project: &'a ProjectV8,
    sim: &'a SimulationParams,
    lines: &mut Vec<Line<'a>>,
) {
    if let Err(err) = sim.check_mode(project) {
        lines.push(Line::styled("Cannot be submitted:", STYLE_ERROR));
        lines.push(Line::default());
        for line in err.to_string().lines() {
            lines.push(Line::styled(format!("  {line}"), STYLE_ERROR));
        }
        lines.push(Line::default());
    }

    match project.mode {
        ProjectV8Mode::Exploration => exploration_lines(project, sim, lines),
        ProjectV8Mode::Comparison => comparison_lines(project, sim, lines),
    }

    if let Some(metadata) = &sim.params.metadata
        && !metadata.is_empty()
    {
        lines.push(Line::default());
        lines.push(field("Metadata", human_metadata(metadata)));
    }

    lines.push(Line::default());

    match &sim.files {
        FilesParams::New { files } => new_files(files, lines),
        FilesParams::Existing { files } => existing_files(files, lines),
    }
}

fn field(name: &str, value: impl Into<String>) -> Line<'_> {
    Line::from(vec![
        Span::styled(format!("{name}: "), STYLE_BOLD),
        Span::styled(value.into(), STYLE_ACCENT),
    ])
}

fn indented(indent: usize, line: Line<'_>) -> Line<'_> {
    let mut spans = vec![Span::raw(" ".repeat(indent))];
    spans.extend(line.spans);
    Line::from(spans).style(line.style)
}

/// The settings a simulation runs with, from its params or from its project.
struct Settings {
    quality: Option<SimulationQualityV8>,
    fluid: Option<FluidV8>,
    fluid_speed: f64,
    fluid_dirs: FluidDirsV8,
    boundary: Option<String>,
    boundary_layer_treatment: Option<BoundaryLayerTreatmentV8>,
    symmetry: Option<SymmetryV8>,
}

impl Settings {
    fn lines(self) -> Vec<Line<'static>> {
        let mut lines = vec![];

        if let Some(quality) = self.quality {
            lines.push(field("Quality", quality.to_string()));
            lines.push(Line::default());
        }

        if let Some(fluid) = self.fluid {
            lines.push(field("Fluid", fluid.to_string()));
        }

        lines.push(field("Speed", format!("{} m/s", self.fluid_speed)));
        lines.push(field(
            "Fluid directions (yaw/pitch)",
            fmt::human_fluid_dirs_v8(self.fluid_dirs.iter()),
        ));

        lines.push(Line::default());

        if let Some(boundary) = self.boundary {
            lines.push(field("Boundary", boundary));
        }

        if let Some(v) = self.boundary_layer_treatment {
            lines.push(field(
                "Boundary layer treatment",
                fmt::human_boundary_layer_treatment_v8(v),
            ));
        }

        if let Some(v) = self.symmetry {
            lines.push(field("Symmetry", v.to_string()));
        }

        lines
    }
}

fn exploration_lines<'a>(
    project: &'a ProjectV8,
    sim: &'a SimulationParams,
    lines: &mut Vec<Line<'a>>,
) {
    let params = &sim.params;

    lines.push(field("Mode", "exploration"));
    lines.push(field("Profile", project.profile.to_string()));
    lines.push(Line::default());

    // NOTE: with the defaults of the API.
    lines.extend(
        Settings {
            quality: Some(params.quality()),
            fluid: Some(params.fluid()),
            fluid_speed: params.fluid_speed().0,
            fluid_dirs: params.fluid_dirs(),
            boundary: Some(
                params
                    .boundary
                    .as_ref()
                    .map_or_else(|| "none".into(), fmt::human_boundary_v8),
            ),
            boundary_layer_treatment: Some(
                params
                    .boundary_layer_treatment
                    .unwrap_or(BoundaryLayerTreatmentV8::WallFunctions),
            ),
            symmetry: Some(params.symmetry.unwrap_or(SymmetryV8::Off)),
        }
        .lines(),
    );
}

/// The settings of the project in a box, so that they stand apart from those of the
/// simulation, which follow.
fn comparison_lines<'a>(
    project: &'a ProjectV8,
    sim: &'a SimulationParams,
    lines: &mut Vec<Line<'a>>,
) {
    lines.push(field("Mode", "comparison"));
    lines.push(field("Profile", project.profile.to_string()));

    // NOTE: the API returns every setting, defaults included.
    if let Some(settings) = &project.comparison_settings {
        lines.push(Line::default());
        lines.extend(boxed(
            "Project settings",
            Settings {
                quality: settings.quality,
                fluid: settings.fluid,
                fluid_speed: settings.fluid_speed.0,
                fluid_dirs: settings.fluid_dirs.clone(),
                boundary: settings
                    .boundary
                    .as_ref()
                    .map(fmt::human_boundary_setup_v8),
                boundary_layer_treatment: settings.boundary_layer_treatment,
                symmetry: settings.symmetry,
            }
            .lines(),
        ));
    }

    // NOTE: only meaningful with a ground or a ceiling.
    if project_has_boundary(project) != Some(false) {
        lines.push(Line::default());
        lines.push(field(
            "Boundary offset",
            format!(
                "{} m",
                sim.params.boundary_offset.as_ref().map_or(0.0, |v| v.0)
            ),
        ));
    }
}

/// Draws a box around `content`, as wide as its widest line, with `title` centered on top.
fn boxed(title: &str, content: Vec<Line<'static>>) -> Vec<Line<'static>> {
    let title_width = Line::raw(title).width();
    let width = content
        .iter()
        .map(Line::width)
        .max()
        .unwrap_or(0)
        .max(title_width + 2);

    let border = |s: String| Span::styled(s, STYLE_DIMMED);

    let mut lines = Vec::with_capacity(content.len() + 2);

    // NOTE: the title is centered, with at least a dash on each side.
    let dashes = width - title_width;
    let left = dashes / 2;

    lines.push(Line::from(vec![
        border(format!("┌{} ", "─".repeat(left))),
        Span::styled(title.to_owned(), STYLE_BOLD),
        border(format!(" {}┐", "─".repeat(dashes - left))),
    ]));

    for line in content {
        let padding = width - line.width();

        let mut spans = vec![border("│ ".into())];
        spans.extend(line.spans);
        spans.push(Span::raw(" ".repeat(padding)));
        spans.push(border(" │".into()));

        lines.push(Line::from(spans));
    }

    lines.push(Line::from(border(format!("└{}┘", "─".repeat(width + 2)))));

    lines
}

fn new_files<'a>(files: &'a [NewFile], lines: &mut Vec<Line<'a>>) {
    if files.is_empty() {
        lines.push(Line::styled(
            "No files present! The simulation cannot be submitted",
            STYLE_ERROR,
        ));
        return;
    }

    lines.push(files_header("Files to upload", files.len()));

    for file in files {
        lines.push(Line::default());
        lines.push(indented(2, field("- Name", file.filename.as_str())));
        lines.push(indented(4, field("Unit", file.params.unit.to_string())));
        lines.push(indented(
            4,
            field("Rotation", human_rotation(file.params.rotation.as_ref())),
        ));
        lines.push(indented(4, field("Size", file.size.to_string())));
        lines.push(Line::default());

        parts_lines(
            file.params
                .parts
                .iter()
                .map(|(name, part)| (name.clone(), part.clone())),
            lines,
        );
    }
}

fn existing_files<'a>(files: &'a [ExistingFile], lines: &mut Vec<Line<'a>>) {
    if files.is_empty() {
        lines.push(Line::styled(
            "No files in `files`! The simulation cannot be submitted",
            STYLE_ERROR,
        ));
        return;
    }

    lines.push(files_header("Uploaded files", files.len()));

    for ExistingFile { file, params } in files {
        lines.push(Line::default());
        lines.push(indented(2, field("- Name", file.name.as_str())));
        lines.push(indented(4, field("Id", file.id.to_string())));

        if file.status != FileStatusV8::Done {
            lines.push(indented(
                4,
                Line::styled(
                    format!(
                        "Status: {} (only files done can be used)",
                        fmt::human_file_status_v8(file.status)
                    ),
                    STYLE_ERROR,
                ),
            ));
        }

        lines.push(indented(
            4,
            field(
                "Unit",
                file.unit.map_or_else(|| "none".into(), |v| v.to_string()),
            ),
        ));
        lines.push(indented(
            4,
            field("Rotation", human_rotation(params.rotation.as_ref())),
        ));
        lines.push(Line::default());

        parts_lines(
            params.parts.iter().map(|settings| {
                let name = file
                    .parts
                    .iter()
                    .find(|part| part.id.0 == settings.id.0)
                    .map_or_else(
                        || settings.id.to_string(),
                        |part| part.name.clone(),
                    );

                (name, PartV8ParamsFromJson::from(settings))
            }),
            lines,
        );
    }
}

fn files_header(title: &str, count: usize) -> Line<'_> {
    Line::from(vec![
        Span::styled(format!("{title} "), STYLE_BOLD),
        Span::styled(format!("({count})"), STYLE_ACCENT),
        Span::styled(":", STYLE_BOLD),
    ])
}

fn parts_lines(
    parts: impl ExactSizeIterator<Item = (String, PartV8ParamsFromJson)>,
    lines: &mut Vec<Line<'_>>,
) {
    if parts.len() == 0 {
        lines.push(indented(
            4,
            Line::styled(
                "No parts configured: each part gets the default settings.",
                STYLE_WARNING,
            ),
        ));
        return;
    }

    lines.push(indented(4, files_header("Parts", parts.len())));

    for (name, part) in parts {
        lines.push(indented(
            6,
            Line::from(vec![
                Span::styled(format!("- {name}: "), STYLE_BOLD),
                Span::styled(human_part(&part), STYLE_ACCENT),
            ]),
        ));
    }
}

fn human_part(part: &PartV8ParamsFromJson) -> String {
    let mut traits = vec![match part.type_ {
        PartSettingsV8Type::Normal => "normal".to_owned(),
        PartSettingsV8Type::Porous => format!(
            "porous (darcy coeff: {}, forchheimer coeff: {})",
            part.darcy_coeff
                .as_ref()
                .map_or_else(|| "<unspecified>".into(), |v| format!("{:?}", v.0)),
            part.forchheimer_coeff
                .as_ref()
                .map_or_else(|| "<unspecified>".into(), |v| format!("{:?}", v.0)),
        ),
        PartSettingsV8Type::FlowMonitor => format!(
            "flow monitor ({})",
            part.flow_monitor_type
                .map_or_else(|| "<unspecified>".into(), |v| v.to_string()),
        ),
    }];

    traits.push(format!("rolling: {}", bool_to_human(part.rolling)));

    if let Some(rotation_model) = part.rotation_model {
        traits.push(format!("rotation model: {rotation_model}"));
    }

    if part.refined {
        traits.push("refined".into());
    }

    traits.join(", ")
}

// NOTE: only the identity, exactly, means no rotation.
#[allow(clippy::float_cmp)]
fn human_rotation(rotation: Option<&QuaternionV8>) -> String {
    match rotation {
        Some(rotation) if rotation.0 != [1.0, 0.0, 0.0, 0.0] => {
            format!("{:?} (quaternion)", rotation.0)
        }
        _ => "none".into(),
    }
}

fn human_metadata(metadata: &SimulationMetadataV8) -> String {
    metadata
        .iter()
        .sorted_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(key, value)| match value.as_deref() {
            Some(value) if !value.is_empty() => format!("{key}:{value}"),
            _ => key.clone(),
        })
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::{Line, boxed, field};

    #[test]
    fn boxes_are_aligned() {
        let lines: Vec<String> = boxed(
            "Title",
            vec![field("Speed", "30 m/s"), Line::default(), field("A", "°")],
        )
        .iter()
        .map(ToString::to_string)
        .collect();

        assert_eq!(
            lines,
            vec![
                "┌──── Title ────┐",
                "│ Speed: 30 m/s │",
                "│               │",
                "│ A: °          │",
                "└───────────────┘",
            ]
        );
    }
}
