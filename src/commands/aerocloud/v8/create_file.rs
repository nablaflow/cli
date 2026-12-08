use crate::{
    aerocloud::types::{FileUnitV8, FileV8},
    args::Args,
    commands::aerocloud::{
        v7::create_model::filename,
        v8::file_submission::{FileSpec, FileSubmitter},
    },
    progress::no_progress,
    utils::new_dynamic_table,
};
use bytesize::ByteSize;
use color_eyre::eyre::{self, WrapErr, bail};
use std::{num::NonZeroU64, path::Path};
use tokio::fs;

pub async fn run(
    args: &Args,
    submitter: &FileSubmitter,
    path: &Path,
    unit: FileUnitV8,
) -> eyre::Result<()> {
    let attr = fs::metadata(path)
        .await
        .with_context(|| format!("checking file `{}`", path.display()))?;

    if !attr.is_file() {
        bail!("`{}` is not a file", path.display());
    }

    let Some(size) = NonZeroU64::new(attr.len()) else {
        bail!("file `{}` is empty", path.display());
    };

    let file = submitter
        .submit_file(
            &FileSpec {
                path: path.to_path_buf(),
                filename: filename(path)?,
                size,
                unit,
            },
            no_progress(),
        )
        .await?;

    if args.json {
        println!("{}", serde_json::to_string(&file)?);
    } else {
        print_human(&file);
    }

    Ok(())
}

fn print_human(file: &FileV8) {
    println!(
        "Created file `{}` ({}) with id {}",
        file.name.as_str(),
        ByteSize::b(file.size.and_then(|s| u64::try_from(s).ok()).unwrap_or(0)),
        file.id
    );

    if file.parts.is_empty() {
        println!("\n<no parts>");
        return;
    }

    let mut table = new_dynamic_table();
    table.set_header(vec![
        "Part id",
        "Name",
        "Center (m)",
        "Dimensions (m)",
        "Watertight",
    ]);

    let fmt_vec3 = |v: Option<[f64; 3]>| {
        v.map_or_else(String::new, |[x, y, z]| format!("{x:.3}, {y:.3}, {z:.3}"))
    };

    for part in &file.parts {
        table.add_row(vec![
            format!("{}", part.id),
            part.name.clone(),
            fmt_vec3(part.center),
            fmt_vec3(part.dimensions),
            part.is_watertight.map_or_else(String::new, |v| {
                if v { "yes" } else { "no" }.into()
            }),
        ]);
    }

    println!("{table}");
}
