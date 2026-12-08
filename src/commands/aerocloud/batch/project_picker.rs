use crate::commands::aerocloud::{
    batch::{Event, Flavor, STYLE_ACCENT, STYLE_BOLD, STYLE_ERROR},
    workspace_label::WorkspaceLabel,
};
use color_eyre::eyre;
use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Rect},
    macros::{line, span},
    symbols::border,
    text::{Line, Span},
    widgets::{
        Block, Cell, Clear, HighlightSpacing, Paragraph, Row, StatefulWidget,
        Table, TableState, Widget, Wrap,
    },
};
use std::marker::PhantomData;
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub struct ProjectPicker<'a, F> {
    workspace: &'a WorkspaceLabel,
    flavor: PhantomData<F>,
}

impl<'a, F> ProjectPicker<'a, F> {
    pub const fn new(workspace: &'a WorkspaceLabel) -> Self {
        Self {
            workspace,
            flavor: PhantomData,
        }
    }
}

#[derive(Debug, Default)]
pub enum ProjectPickerState<F: Flavor> {
    #[default]
    Loading,
    Failed(eyre::Report),
    Selecting {
        projects: Vec<F::Project>,
        table_state: TableState,
    },
}

pub fn refresh_projects_in_background<F: Flavor>(
    flavor: F,
    tx: mpsc::Sender<Event<F>>,
) {
    tokio::spawn(async move {
        tx.send(Event::ProjectsLoading).await?;

        let res = flavor.fetch_projects().await;
        tx.send(Event::ProjectsUpdated(res)).await?;

        Ok::<(), eyre::Report>(())
    });
}

impl<F: Flavor> ProjectPickerState<F> {
    pub async fn handle_event(
        &mut self,
        event: Event<F>,
        flavor: F,
        tx: mpsc::Sender<Event<F>>,
    ) -> eyre::Result<()> {
        if let Event::KeyPressed(key_event) = &event
            && (key_event.code == KeyCode::Esc
                || (key_event.code == KeyCode::Char('c')
                    && key_event.modifiers == KeyModifiers::CONTROL))
        {
            tx.send(Event::Exit).await?;

            return Ok(());
        }

        if let Event::ProjectsUpdated(Ok(projects)) = event {
            let mut table_state = TableState::default();
            table_state.select_first();

            *self = Self::Selecting {
                projects,
                table_state,
            };

            return Ok(());
        }

        if matches!(event, Event::ProjectsLoading) {
            *self = Self::Loading;

            return Ok(());
        }

        match self {
            Self::Loading => {
                if let Event::ProjectsUpdated(Err(err)) = event {
                    *self = Self::Failed(err);
                }
            }
            Self::Failed(..) => match event {
                Event::KeyPressed(key_event)
                    if key_event.code == KeyCode::Char('r') =>
                {
                    refresh_projects_in_background(flavor, tx);
                }
                _ => {}
            },
            Self::Selecting {
                projects,
                table_state,
            } => match event {
                Event::KeyPressed(key_event) if key_event.code == KeyCode::Up => {
                    table_state.select_previous();
                }
                Event::KeyPressed(key_event)
                    if key_event.code == KeyCode::Down =>
                {
                    table_state.select_next();
                }
                Event::KeyPressed(key_event)
                    if key_event.code == KeyCode::Char('r') =>
                {
                    refresh_projects_in_background(flavor, tx);
                }
                Event::KeyPressed(key_event)
                    if key_event.code == KeyCode::Enter =>
                {
                    if let Some(idx) = table_state.selected() {
                        tx.send(Event::ProjectSelected(Box::new(
                            projects.remove(idx),
                        )))
                        .await?;
                    }
                }
                _ => {}
            },
        }

        Ok(())
    }
}

impl<F: Flavor> StatefulWidget for &ProjectPicker<'_, F> {
    type State = ProjectPickerState<F>;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        Clear.render(area, buf);

        let mut title = vec![Span::from(" Select a project from ")];
        title.extend(self.workspace.spans());
        title.push(" ".into());
        let title = Line::from(title).style(STYLE_BOLD);

        let instructions = line![
            " (",
            span!(STYLE_ACCENT; "esc"),
            ") quit | (",
            span!(STYLE_ACCENT; "↑/↓"),
            ") scroll | (",
            span!(STYLE_ACCENT; "enter"),
            ") select | (",
            span!(STYLE_ACCENT; "r"),
            ") refresh ",
        ];

        let main_block = Block::bordered()
            .title(title.centered())
            .title_bottom(instructions.centered())
            .border_set(border::THICK);

        match state {
            ProjectPickerState::Loading => {
                let inner_area = main_block
                    .inner(area)
                    .centered_vertically(Constraint::Percentage(20));

                line![span!(STYLE_BOLD; "Loading...")]
                    .centered()
                    .render(inner_area, buf);

                main_block.render(area, buf);
            }
            ProjectPickerState::Failed(err) => {
                let inner_area = main_block
                    .inner(area)
                    .centered_vertically(Constraint::Percentage(20));

                Paragraph::new(span!(STYLE_ERROR; format!("Failed: {err}")))
                    .wrap(Wrap { trim: true })
                    .centered()
                    .render(inner_area, buf);

                main_block.render(area, buf);
            }
            ProjectPickerState::Selecting {
                projects,
                table_state,
            } => {
                let widths = F::PROJECT_COLUMNS.iter().map(|(_, width)| *width);

                let table = Table::new(
                    projects.iter().map(|p| Row::new(F::project_cells(p))),
                    widths,
                )
                .header(
                    Row::new(F::PROJECT_COLUMNS.iter().map(|(header, _)| {
                        Cell::from(span!(STYLE_BOLD; *header))
                    }))
                    .top_margin(1)
                    .bottom_margin(1),
                )
                .block(main_block)
                .highlight_spacing(HighlightSpacing::Always)
                .highlight_symbol(">> ")
                .row_highlight_style(STYLE_ACCENT);

                StatefulWidget::render(table, area, buf, table_state);
            }
        }
    }
}
