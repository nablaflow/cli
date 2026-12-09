use crate::{
    aerocloud::{
        fmt,
        types::{
            Id, ListPageSimulationsV8, PaginationOffset, ProjectV8,
            SimulationResultsV8FluidDirsItem, SimulationV8,
        },
        v8::{SimulationsFilter, V8Client},
    },
    args::{Args, ResultsFrame},
    fmt::{NOT_AVAILABLE, link},
    utils::new_dynamic_table,
};
use chrono::Local;
use color_eyre::eyre;
use itertools::Itertools;

pub async fn run(
    args: &Args,
    client: &V8Client,
    project_id: &Id,
    show_results: Option<ResultsFrame>,
    filter: &SimulationsFilter,
) -> eyre::Result<()> {
    let mut all_items = vec![];
    let mut offset = PaginationOffset(0u64);

    loop {
        let ListPageSimulationsV8 { items, nav } = client
            .simulations_v8_list(project_id, None, Some(&offset), filter)
            .await?
            .into_inner();

        all_items.extend(items);

        if let Some(next_offset) = nav.next_offset {
            offset = PaginationOffset(next_offset);
        } else {
            break;
        }
    }

    if args.json {
        println!("{}", serde_json::to_string(&all_items)?);
    } else {
        let project = client.projects_v8_get(project_id).await?.into_inner();

        if let Some(frame) = show_results {
            print_results_human(&project, &all_items, frame);
        } else {
            print_human(&project, &all_items);
        }
    }

    Ok(())
}

fn print_project(project: &ProjectV8) {
    println!(
        "Project: `{}` ({}, {}) {}",
        project.name,
        project.profile,
        project.mode,
        link(&project.browser_url)
    );
}

fn print_human(project: &ProjectV8, items: &[SimulationV8]) {
    print_project(project);

    if items.is_empty() {
        println!("\n<empty>");
        return;
    }

    let mut table = new_dynamic_table();
    table.set_header(vec![
        "Id",
        "Name",
        "Status",
        "Quality",
        "Yaw/pitch",
        "Fluid & Speed",
        "Boundary",
        "Boundary layer treatment",
        "Files",
        "Metadata",
        "Created at",
        "",
    ]);

    for sim in items {
        table.add_row(vec![
            format!("{}", sim.id),
            sim.name.clone(),
            fmt::human_simulation_status_v8(sim.status).into(),
            format!("{}", sim.params.quality),
            fmt::human_fluid_dirs_v8(sim.params.fluid_dirs.iter()),
            format!("{}, {} m/s", sim.params.fluid, sim.params.fluid_speed),
            fmt::human_boundary_v8(&sim.params.boundary),
            sim.params
                .boundary_layer_treatment
                .map_or(NOT_AVAILABLE, fmt::human_boundary_layer_treatment_v8)
                .into(),
            sim.params.files.len().to_string(),
            sim.metadata
                .iter()
                .sorted_by(|(a, _), (b, _)| a.cmp(b))
                .map(|(key, value)| match value.as_deref() {
                    Some(value) if !value.is_empty() => format!("{key}:{value}"),
                    _ => key.clone(),
                })
                .join(" "),
            format!("{}", sim.created_at.with_timezone(&Local)),
            link(&sim.browser_url),
        ]);
    }

    println!("{table}");
}

fn print_results_human(
    project: &ProjectV8,
    items: &[SimulationV8],
    frame: ResultsFrame,
) {
    print_project(project);

    let items: Vec<(&SimulationV8, &SimulationResultsV8FluidDirsItem)> = items
        .iter()
        .filter_map(|sim| sim.results.as_ref().map(|results| (sim, results)))
        .flat_map(|(sim, results)| {
            results.fluid_dirs.iter().map(move |res| (sim, res))
        })
        .collect();

    if items.is_empty() {
        println!("\n<empty>");
        return;
    }

    let frame_headers = match frame {
        ResultsFrame::Wind => [
            "Fd", "Fs", "Fl", "M-roll", "M-pitch", "M-yaw", "Cd", "Cs", "Cl",
            "C-roll", "C-pitch", "C-yaw", "CdA", "CsA", "ClA",
        ],
        ResultsFrame::Model => [
            "Fx", "Fy", "Fz", "Mx", "My", "Mz", "Cfx", "Cfy", "Cfz", "Cmx",
            "Cmy", "Cmz", "CfxA", "CfyA", "CfzA",
        ],
    };

    let mut table = new_dynamic_table();
    table.set_header(
        [
            "Name",
            "Quality",
            "Yaw",
            "Pitch",
            "Fluid & Speed",
            "Surface",
            "Ref. area",
        ]
        .into_iter()
        .chain(frame_headers)
        .chain(["Heat transfer", "Heat transfer coeff"]),
    );

    for (sim, res) in items {
        let frame_cells = match frame {
            ResultsFrame::Wind => {
                let w = &res.wind_aligned;
                frame_cells(
                    [w.f_drag, w.f_side, w.f_lift],
                    [w.m_roll, w.m_pitch, w.m_yaw],
                    [w.c_drag, w.c_side, w.c_lift],
                    [w.c_roll, w.c_pitch, w.c_yaw],
                    [w.c_drag_area, w.c_side_area, w.c_lift_area],
                )
            }
            ResultsFrame::Model => {
                let m = &res.model_aligned;
                frame_cells(
                    [m.f_x, m.f_y, m.f_z],
                    [m.m_x, m.m_y, m.m_z],
                    [m.c_x, m.c_y, m.c_z],
                    [m.c_m_x, m.c_m_y, m.c_m_z],
                    [m.c_x_area, m.c_y_area, m.c_z_area],
                )
            }
        };

        table.add_row(
            [
                sim.name.clone(),
                format!("{}", sim.params.quality),
                format!("{}°", res.yaw),
                format!("{}°", res.pitch),
                format!("{}, {} m/s", sim.params.fluid, sim.params.fluid_speed),
                format!("{:.2} m²", res.surface_area),
                format!("{:.3} m²", res.reference_area),
            ]
            .into_iter()
            .chain(frame_cells)
            .chain([
                format!("{:.2} W/K", res.heat_transfer),
                format!("{:.2} W/m²K", res.heat_transfer_coefficient),
            ])
            .collect::<Vec<_>>(),
        );
    }

    for col in table.column_iter_mut().skip(2) {
        col.set_cell_alignment(comfy_table::CellAlignment::Right);
    }

    println!("{table}");
}

fn frame_cells(
    forces: [f64; 3],
    moments: [f64; 3],
    force_coeffs: [f64; 3],
    moment_coeffs: [f64; 3],
    coeff_areas: [f64; 3],
) -> impl Iterator<Item = String> {
    forces
        .into_iter()
        .map(|v| format!("{v:.2} N"))
        .chain(moments.into_iter().map(|v| format!("{v:.2} Nm")))
        .chain(force_coeffs.into_iter().map(|v| format!("{v:.3}")))
        .chain(moment_coeffs.into_iter().map(|v| format!("{v:.3}")))
        .chain(coeff_areas.into_iter().map(|v| format!("{v:.3} m²")))
}
