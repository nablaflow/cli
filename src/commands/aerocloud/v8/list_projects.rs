use crate::{
    aerocloud::{
        types::{ListPageProjectsV8, PaginationOffset, ProjectStatus, ProjectV8},
        v8::V8Client,
    },
    args::Args,
    fmt::link,
    utils::new_dynamic_table,
};
use chrono::Local;
use color_eyre::eyre;

pub async fn run(
    args: &Args,
    client: &V8Client,
    status: Option<ProjectStatus>,
) -> eyre::Result<()> {
    let mut all_items = vec![];
    let mut offset = PaginationOffset(0u64);

    loop {
        let ListPageProjectsV8 { items, nav } = client
            .projects_v8_list(None, Some(&offset), status)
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

fn print_human(projects: &[ProjectV8]) {
    if projects.is_empty() {
        println!("<empty>");
        return;
    }

    let mut table = new_dynamic_table();
    table.set_header(vec![
        "Id",
        "Name",
        "Profile",
        "Mode",
        "Status",
        "Created at",
        "",
    ]);

    for project in projects {
        table.add_row(vec![
            format!("{}", project.id),
            project.name.clone(),
            format!("{}", project.profile),
            format!("{}", project.mode),
            format!("{}", project.status),
            format!("{}", project.created_at.with_timezone(&Local)),
            link(&project.browser_url),
        ]);
    }

    println!("{table}");
}
