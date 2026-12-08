//! The params of a v7 simulation, in the detail pane.

use crate::{
    aerocloud::{
        fmt,
        types::{
            Ceiling, CeilingCondition, ModelV7, ModelV7FilesItem, Quaternion,
        },
    },
    commands::aerocloud::{
        batch::{
            STYLE_ACCENT, STYLE_BOLD, STYLE_ERROR, STYLE_WARNING, bool_to_human,
        },
        v7::batch::simulation_params::{
            FileParams, ModelParams, SimulationParams,
        },
    },
};
use itertools::Itertools;
use ratatui::text::{Line, Span};

pub fn lines<'a>(sim: &'a SimulationParams, lines: &mut Vec<Line<'a>>) {
    general_lines(sim, lines);

    lines.push(Line::default());

    match &sim.model_params {
        ModelParams::New { files } => new_model(files, lines),
        ModelParams::Existing { model } => existing_model(model, lines),
    }
}

#[allow(clippy::too_many_lines)]
fn general_lines<'a>(sim: &'a SimulationParams, lines: &mut Vec<Line<'a>>) {
    lines.push(Line::from(vec![
        Span::styled("Revision: ", STYLE_BOLD),
        Span::styled(sim.params.revision_or_placeholder(), STYLE_ACCENT),
    ]));

    lines.push(Line::default());

    lines.push(Line::from(vec![
        Span::styled("Quality: ", STYLE_BOLD),
        Span::styled(sim.params.quality.to_string(), STYLE_ACCENT),
    ]));

    lines.push(Line::default());

    lines.push(Line::from(vec![
        Span::styled("Yaw angles: ", STYLE_BOLD),
        Span::styled(
            sim.params
                .yaw_angles
                .iter()
                .map(|yaw_angle| format!("{yaw_angle}°"))
                .join(", "),
            STYLE_ACCENT,
        ),
    ]));

    lines.push(Line::default());

    lines.push(Line::from(vec![
        Span::styled("Fluid: ", STYLE_BOLD),
        Span::styled(sim.params.fluid.to_string(), STYLE_ACCENT),
    ]));
    lines.push(Line::from(vec![
        Span::styled("Speed: ", STYLE_BOLD),
        Span::styled(format!("{} m/s", sim.params.fluid_speed), STYLE_ACCENT),
    ]));

    lines.push(Line::default());

    if let Some((boundary, offset, is_moving)) =
        match (sim.params.has_ground, &sim.params.ceiling) {
            (true, _) => Some((
                "ground",
                sim.params.ground_offset.0,
                sim.params.is_ground_moving,
            )),
            (_, Some(Ceiling { offset, condition })) => Some((
                "ceiling",
                offset.0,
                *condition == CeilingCondition::Moving,
            )),
            _ => None,
        }
    {
        lines.push(Line::from(vec![
            Span::styled("Boundary: ", STYLE_BOLD),
            Span::styled(boundary, STYLE_ACCENT),
        ]));

        lines.push(Line::from(vec![
            Span::styled("Offset: ", STYLE_BOLD),
            Span::styled(format!("{offset} m"), STYLE_ACCENT),
        ]));
        lines.push(Line::from(vec![
            Span::styled("Moving: ", STYLE_BOLD),
            Span::styled(bool_to_human(is_moving), STYLE_ACCENT),
        ]));

        if sim.params.has_ground {
            lines.push(Line::from(vec![
                Span::styled("Tyre plinth: ", STYLE_BOLD),
                Span::styled(
                    bool_to_human(sim.params.has_tyre_plinth),
                    STYLE_ACCENT,
                ),
            ]));
        }
    } else {
        lines.push(Line::from(vec![
            Span::styled("Boundary: ", STYLE_BOLD),
            Span::styled("no", STYLE_ACCENT),
        ]));
    }

    if let Some(v) = sim.params.boundary_layer_treatment {
        lines.push(Line::default());

        lines.push(Line::from(vec![
            Span::styled("Boundary layer treatment: ", STYLE_BOLD),
            Span::styled(fmt::human_boundary_layer_treatment(v), STYLE_ACCENT),
        ]));
    }

    lines.push(Line::default());

    lines.push(Line::from(vec![
        Span::styled("Assistant: ", STYLE_BOLD),
        Span::styled(bool_to_human(sim.params.assistant), STYLE_ACCENT),
    ]));

    lines.push(Line::default());

    lines.push(Line::from(vec![
        Span::styled("Symmetry: ", STYLE_BOLD),
        Span::styled(fmt::human_symmetry(sim.params.symmetry), STYLE_ACCENT),
    ]));
}

fn new_model<'a>(files: &'a [FileParams], lines: &mut Vec<Line<'a>>) {
    lines.push(Line::from(vec![Span::styled(
        "New model to upload.",
        STYLE_BOLD,
    )]));

    lines.push(Line::default());

    if files.is_empty() {
        lines.push(Line::styled(
            "No files present! The simulation cannot be submitted",
            STYLE_ERROR,
        ));
    } else {
        lines.push(Line::from(vec![
            Span::styled("Files ", STYLE_BOLD),
            Span::styled(format!("({})", files.len()), STYLE_ACCENT),
            Span::styled(":", STYLE_BOLD),
        ]));
    }

    for file in files {
        lines.push(Line::default());

        lines.push(Line::from(vec![
            Span::raw("  - "),
            Span::styled("Name: ", STYLE_BOLD),
            Span::styled((*file.filename).clone(), STYLE_ACCENT),
        ]));
        lines.push(Line::from(vec![
            Span::raw("    "),
            Span::styled("Unit: ", STYLE_BOLD),
            Span::styled(format!("{}", file.params.unit), STYLE_ACCENT),
        ]));

        lines.push(Line::from(vec![
            Span::raw("    "),
            Span::styled("Rotation: ", STYLE_BOLD),
            if let Some(rotation) = &file.params.rotation {
                Span::styled(
                    format!("{:?} (quaternion)", rotation.0),
                    STYLE_ACCENT,
                )
            } else {
                Span::styled("none", STYLE_ACCENT)
            },
        ]));

        lines.push(Line::from(vec![
            Span::raw("    "),
            Span::styled("Size: ", STYLE_BOLD),
            Span::styled(format!("{}", file.size), STYLE_ACCENT),
        ]));

        lines.push(Line::default());

        new_parts_lines(file, lines);
    }
}

fn existing_model<'a>(model: &'a ModelV7, lines: &mut Vec<Line<'a>>) {
    lines.push(Line::from(vec![
        Span::styled("Reusable model: ", STYLE_BOLD),
        Span::styled(model.name.clone(), STYLE_ACCENT),
    ]));

    lines.push(Line::default());

    lines.push(Line::from(vec![
        Span::styled("Files ", STYLE_BOLD),
        Span::styled(format!("({})", model.files.len()), STYLE_ACCENT),
        Span::styled(":", STYLE_BOLD),
    ]));

    for file in &model.files {
        lines.push(Line::default());

        lines.push(Line::from(vec![
            Span::raw("  - "),
            Span::styled("Name: ", STYLE_BOLD),
            Span::styled((*file.name).clone(), STYLE_ACCENT),
        ]));
        lines.push(Line::from(vec![
            Span::raw("    "),
            Span::styled("Unit: ", STYLE_BOLD),
            Span::styled(format!("{}", file.unit), STYLE_ACCENT),
        ]));

        lines.push(Line::from(vec![
            Span::raw("    "),
            Span::styled("Rotation: ", STYLE_BOLD),
            if file.rotation == Quaternion([1.0, 0.0, 0.0, 0.0]) {
                Span::styled("none", STYLE_ACCENT)
            } else {
                Span::styled(
                    format!("{:?} (quaternion)", file.rotation.0),
                    STYLE_ACCENT,
                )
            },
        ]));

        lines.push(Line::default());

        existing_parts_lines(file, lines);
    }
}

fn new_parts_lines<'a>(file: &'a FileParams, lines: &mut Vec<Line<'a>>) {
    let parts = &file.params.parts;

    if parts.is_empty() {
        lines.push(Line::from(vec![
            Span::raw("    "),
            Span::styled(
                "No parts configured. What the file contains will be used as is.",
                STYLE_WARNING,
            ),
        ]));

        return;
    }

    lines.push(Line::from(vec![
        Span::raw("    "),
        Span::styled("Parts ", STYLE_BOLD),
        Span::styled(format!("({})", parts.len()), STYLE_ACCENT),
        Span::styled(":", STYLE_BOLD),
    ]));

    for (name, part) in parts {
        lines.push(Line::default());

        lines.push(Line::from(vec![
            Span::raw("      - "),
            Span::styled("Name: ", STYLE_BOLD),
            Span::styled(name, STYLE_ACCENT),
        ]));

        lines.push(Line::from(vec![
            Span::raw("        "),
            Span::styled("Rolling: ", STYLE_BOLD),
            Span::styled(
                bool_to_human(part.rolling.unwrap_or(false)),
                STYLE_ACCENT,
            ),
        ]));

        let is_flow_monitor = part.is_flow_monitor.unwrap_or(false);

        lines.push(Line::from(vec![
            Span::raw("        "),
            Span::styled("Flow Monitor: ", STYLE_BOLD),
            Span::styled(bool_to_human(is_flow_monitor), STYLE_ACCENT),
        ]));

        if is_flow_monitor {
            lines.push(Line::from(vec![
                Span::raw("        "),
                Span::styled("Flow monitor type: ", STYLE_BOLD),
                if let Some(flow_monitor_type) = &part.flow_monitor_type {
                    Span::styled(format!("{flow_monitor_type}"), STYLE_ACCENT)
                } else {
                    Span::styled(
                        "<unspecified> (required when part is marked as flow monitor)",
                        STYLE_ERROR
                    )
                }
            ]));
        }

        let is_porous = part.is_porous.unwrap_or(false);

        lines.push(Line::from(vec![
            Span::raw("        "),
            Span::styled("Porous: ", STYLE_BOLD),
            Span::styled(bool_to_human(is_porous), STYLE_ACCENT),
        ]));

        if is_porous {
            lines.push(Line::from(vec![
                Span::raw("        "),
                Span::styled("Darcy coeff: ", STYLE_BOLD),
                if let Some(darcy_coeff) = &part.darcy_coeff {
                    Span::styled(format!("{darcy_coeff}"), STYLE_ACCENT)
                } else {
                    Span::styled(
                        "<unspecified> (required when part is marked as porous)",
                        STYLE_ERROR,
                    )
                },
            ]));

            lines.push(Line::from(vec![
                Span::raw("        "),
                Span::styled("Forchheimer coeff: ", STYLE_BOLD),
                if let Some(forchheimer_coeff) = &part.forchheimer_coeff {
                    Span::styled(format!("{forchheimer_coeff}"), STYLE_ACCENT)
                } else {
                    Span::styled(
                        "<unspecified> (required when part is marked as porous)",
                        STYLE_ERROR,
                    )
                },
            ]));
        }
    }
}

fn existing_parts_lines<'a>(
    file: &'a ModelV7FilesItem,
    lines: &mut Vec<Line<'a>>,
) {
    let parts = &file.parts;

    if parts.is_empty() {
        lines.push(Line::from(vec![
            Span::raw("    "),
            Span::styled(
                "No parts configured. What the file contains will be used as is.",
                STYLE_WARNING,
            ),
        ]));

        return;
    }

    lines.push(Line::from(vec![
        Span::raw("    "),
        Span::styled("Parts ", STYLE_BOLD),
        Span::styled(format!("({})", parts.len()), STYLE_ACCENT),
        Span::styled(":", STYLE_BOLD),
    ]));

    for part in parts {
        lines.push(Line::default());

        lines.push(Line::from(vec![
            Span::raw("      - "),
            Span::styled("Name: ", STYLE_BOLD),
            Span::styled(part.name.clone(), STYLE_ACCENT),
        ]));

        lines.push(Line::from(vec![
            Span::raw("        "),
            Span::styled("Rolling: ", STYLE_BOLD),
            Span::styled(bool_to_human(part.rolling), STYLE_ACCENT),
        ]));

        let is_porous = part.is_porous.unwrap_or(false);

        lines.push(Line::from(vec![
            Span::raw("        "),
            Span::styled("Porous: ", STYLE_BOLD),
            Span::styled(bool_to_human(is_porous), STYLE_ACCENT),
        ]));

        if is_porous {
            lines.push(Line::from(vec![
                Span::raw("        "),
                Span::styled("Darcy coeff: ", STYLE_BOLD),
                if let Some(darcy_coeff) = &part.darcy_coeff {
                    Span::styled(format!("{darcy_coeff}"), STYLE_ACCENT)
                } else {
                    Span::styled(
                        "<unspecified> (required when part is marked as porous)",
                        STYLE_ERROR,
                    )
                },
            ]));

            lines.push(Line::from(vec![
                Span::raw("        "),
                Span::styled("Forchheimer coeff: ", STYLE_BOLD),
                if let Some(forchheimer_coeff) = &part.forchheimer_coeff {
                    Span::styled(format!("{forchheimer_coeff}"), STYLE_ACCENT)
                } else {
                    Span::styled(
                        "<unspecified> (required when part is marked as porous)",
                        STYLE_ERROR,
                    )
                },
            ]));
        }
    }
}
