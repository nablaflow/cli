use crate::{
    aerocloud::{
        fmt,
        types::{FileStatusV8, FileV8, ListPageFilesV8, PaginationOffset},
        v8::V8Client,
    },
    args::Args,
    fmt::NOT_AVAILABLE,
    utils::new_dynamic_table,
};
use bytesize::ByteSize;
use chrono::Local;
use color_eyre::eyre;

pub async fn run(
    args: &Args,
    client: &V8Client,
    status: Option<FileStatusV8>,
    unused: Option<bool>,
) -> eyre::Result<()> {
    let mut all_items = vec![];
    let mut offset = PaginationOffset(0u64);

    loop {
        let ListPageFilesV8 { items, nav } = client
            .files_v8_list(None, Some(&offset), status, unused)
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
        print_human(&all_items);
    }

    Ok(())
}

fn print_human(files: &[FileV8]) {
    if files.is_empty() {
        println!("<empty>");
        return;
    }

    let mut table = new_dynamic_table();
    table.set_header(vec![
        "Id",
        "Name",
        "Size",
        "Unit",
        "Status",
        "Parts",
        "Simulations",
        "Expires at",
        "Created at",
    ]);

    for file in files {
        table.add_row(vec![
            format!("{}", file.id),
            file.name.to_string(),
            file.size
                .and_then(|size| u64::try_from(size).ok())
                .map_or_else(
                    || NOT_AVAILABLE.into(),
                    |size| ByteSize::b(size).to_string(),
                ),
            file.unit
                .map_or_else(|| NOT_AVAILABLE.into(), |unit| unit.to_string()),
            match &file.error {
                Some(error) => format!(
                    "{}: {}",
                    fmt::human_file_status_v8(file.status),
                    error.message
                ),
                None => fmt::human_file_status_v8(file.status).into(),
            },
            file.parts.len().to_string(),
            file.simulation_ids.len().to_string(),
            file.expires_at.map_or_else(
                || NOT_AVAILABLE.into(),
                |at| at.with_timezone(&Local).to_string(),
            ),
            format!("{}", file.created_at.with_timezone(&Local)),
        ]);
    }

    println!("{table}");
}
