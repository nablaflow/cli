use crate::aerocloud::types::{
    BoundaryConditionV8, BoundaryLayerTreatment, BoundaryLayerTreatmentV8,
    BoundarySetupV8, BoundaryV8, CeilingSetupV8, CeilingV8, CeilingV8Type,
    FileStatusV8, FluidDirV8, GroundSetupV8, GroundV8, GroundV8Type,
    OrganisationApiAccess, SimulationStatus, SimulationStatusV8, Symmetry,
};
use itertools::Itertools;
use std::fmt::Write as _;

pub const fn human_simulation_status(v: SimulationStatus) -> &'static str {
    match v {
        SimulationStatus::Progress => "in progress",
        SimulationStatus::Success => "succeeded",
        SimulationStatus::Expired => "expired",
        SimulationStatus::Draft => "draft",
    }
}

pub const fn human_boundary_layer_treatment(
    v: BoundaryLayerTreatment,
) -> &'static str {
    match v {
        BoundaryLayerTreatment::WallFunctions => "wall functions",
        BoundaryLayerTreatment::ResolvedBoundaryLayer => {
            "resolved boundary layer"
        }
    }
}

pub const fn human_symmetry(v: Symmetry) -> &'static str {
    match v {
        Symmetry::Off => "off",
        Symmetry::Center => "center",
        Symmetry::Left => "left",
        Symmetry::Right => "right",
    }
}

pub const fn human_organisation_api_access(
    v: OrganisationApiAccess,
) -> &'static str {
    match v {
        OrganisationApiAccess::None => "none",
        OrganisationApiAccess::Read => "read-only",
        OrganisationApiAccess::ReadWrite => "read/write",
    }
}

pub const fn human_simulation_status_v8(v: SimulationStatusV8) -> &'static str {
    match v {
        SimulationStatusV8::Draft => "draft",
        SimulationStatusV8::InProgress => "in progress",
        SimulationStatusV8::Completed => "completed",
        SimulationStatusV8::Expired => "expired",
    }
}

pub const fn human_boundary_layer_treatment_v8(
    v: BoundaryLayerTreatmentV8,
) -> &'static str {
    match v {
        BoundaryLayerTreatmentV8::WallFunctions => "wall functions",
        BoundaryLayerTreatmentV8::ResolvedBoundaryLayer => {
            "resolved boundary layer"
        }
    }
}

pub const fn human_file_status_v8(v: FileStatusV8) -> &'static str {
    match v {
        FileStatusV8::Uploading => "uploading",
        FileStatusV8::Preprocessing => "preprocessing",
        FileStatusV8::Error => "error",
        FileStatusV8::Done => "done",
    }
}

pub fn human_boundary_v8(v: &BoundaryV8) -> String {
    let (kind, condition, offset, has_tyre_plinth) = match v {
        BoundaryV8::BoundaryNoneV8(_) => return "none".into(),
        BoundaryV8::GroundV8(GroundV8 {
            condition,
            offset,
            has_tyre_plinth,
            ..
        }) => ("ground", condition, offset, *has_tyre_plinth),
        BoundaryV8::CeilingV8(CeilingV8 {
            condition, offset, ..
        }) => ("ceiling", condition, offset, false),
    };

    let mut s = format!(
        "{kind}, {}",
        match condition {
            BoundaryConditionV8::Moving => "moving",
            BoundaryConditionV8::Slip => "slip",
        }
    );

    if let Some(offset) = offset.as_ref().filter(|offset| offset.0 != 0.0) {
        let _ = write!(s, ", offset: {:.2} m", offset.0);
    }

    if has_tyre_plinth {
        s.push_str(", tyre plinth");
    }

    s
}

/// The boundary of a comparison project, without the offset each simulation sets.
pub fn human_boundary_setup_v8(v: &BoundarySetupV8) -> String {
    human_boundary_v8(&match v {
        BoundarySetupV8::BoundaryNoneV8(none) => {
            BoundaryV8::BoundaryNoneV8(none.clone())
        }
        BoundarySetupV8::GroundSetupV8(GroundSetupV8 {
            condition,
            has_tyre_plinth,
            ..
        }) => BoundaryV8::GroundV8(GroundV8 {
            condition: *condition,
            has_tyre_plinth: *has_tyre_plinth,
            offset: None,
            type_: GroundV8Type::Ground,
        }),
        BoundarySetupV8::CeilingSetupV8(CeilingSetupV8 { condition, .. }) => {
            BoundaryV8::CeilingV8(CeilingV8 {
                condition: *condition,
                offset: None,
                type_: CeilingV8Type::Ceiling,
            })
        }
    })
}

/// E.g. `10°/0°, 20°/5°` as `yaw/pitch`.
pub fn human_fluid_dirs_v8<'a>(
    dirs: impl IntoIterator<Item = &'a FluidDirV8>,
) -> String {
    dirs.into_iter()
        .map(|FluidDirV8 { yaw, pitch }| format!("{yaw}°/{pitch}°"))
        .join(", ")
}
