use crate::commands::aerocloud::batch::{
    Flavor, STYLE_ACCENT, STYLE_BOLD, STYLE_DIMMED, STYLE_ERROR, STYLE_NORMAL,
    STYLE_SUCCESS, STYLE_WARNING,
    sim::{BatchSim, SubmissionState},
};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    macros::{line, span},
    symbols::border,
    text::{Line, Span, Text},
    widgets::{
        Block, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState,
        StatefulWidget, Widget, Wrap,
    },
};
use std::borrow::Cow;

const HORIZONTAL_SCROLL_STEP: u16 = 8;

#[derive(Debug, Default)]
pub struct SimulationDetailState {
    scrollbar: ScrollbarState,
    left: u16,
}

impl SimulationDetailState {
    /// Scrolls back to the top-left corner, e.g. when another simulation is selected.
    pub fn reset(&mut self) {
        self.scrollbar.first();
        self.left = 0;
    }

    pub fn scroll_up(&mut self) {
        self.scrollbar.prev();
    }

    pub fn scroll_down(&mut self) {
        self.scrollbar.next();
    }

    pub const fn pan_left(&mut self) {
        self.left = self.left.saturating_sub(HORIZONTAL_SCROLL_STEP);
    }

    pub const fn pan_right(&mut self) {
        self.left = self.left.saturating_add(HORIZONTAL_SCROLL_STEP);
    }
}

pub struct SimulationDetail<'a, F: Flavor> {
    pub project: &'a F::Project,
    pub has_focus: bool,
    pub is_dimmed: bool,
    pub sim: Option<&'a BatchSim<F::Sim>>,
}

impl<'a, F: Flavor> SimulationDetail<'a, F> {
    const GENERIC_TITLE: &'static str = " Params ";

    fn block(&self) -> Block<'_> {
        let block = Block::bordered()
            .title(Line::from(self.block_title()).centered())
            .border_set(border::PLAIN)
            .border_style(if self.has_focus {
                STYLE_NORMAL
            } else {
                STYLE_DIMMED
            })
            .style(if self.is_dimmed {
                STYLE_DIMMED
            } else {
                STYLE_NORMAL
            });

        if self.has_focus && self.sim.is_some() {
            block.title_bottom(Self::instructions().centered())
        } else {
            block
        }
    }

    fn instructions() -> Line<'static> {
        line![
            " (",
            span!(STYLE_ACCENT; "↑/↓"),
            ") scroll | (",
            span!(STYLE_ACCENT; "←/→"),
            ") pan | (",
            span!(STYLE_ACCENT; "shift+↑/↓"),
            ") prev/next sim ",
        ]
    }

    fn block_title(&self) -> Cow<'_, str> {
        let Some(sim) = self.sim else {
            return Self::GENERIC_TITLE.into();
        };

        format!(" {} ", sim.name).into()
    }

    fn submission_state(sim: &'a BatchSim<F::Sim>, lines: &mut Vec<Line<'a>>) {
        match sim.submission_state {
            SubmissionState::Ready | SubmissionState::Sending => {
                return;
            }
            SubmissionState::Error(ref err) => {
                lines.push(Line::raw("Error on submission:").style(STYLE_ERROR));
                lines.push(Line::default());

                for line in err.lines() {
                    lines.push(
                        Line::from(vec![Span::from("  "), Span::from(line)])
                            .style(STYLE_ERROR),
                    );
                }
            }
            SubmissionState::Sent {
                ref browser_url,
                draft,
                ..
            } => {
                if draft {
                    lines.push(
                        Line::from(
                            "Created as a draft: no credits are charged until it's submitted.",
                        )
                        .style(STYLE_SUCCESS),
                    );
                }

                lines.push(
                    Line::from(format!("Open in browser: {browser_url}"))
                        .style(STYLE_SUCCESS),
                );
            }
        }

        lines.push(Line::default());
    }

    fn general_lines(sim: &'a BatchSim<F::Sim>, lines: &mut Vec<Line<'a>>) {
        if !sim.selected {
            lines.push(Line::from(vec![Span::styled(
                "Not selected, will not be submitted.",
                STYLE_WARNING,
            )]));
            lines.push(Line::default());
        }

        lines.push(Line::from(vec![
            Span::styled("Dir: ", STYLE_BOLD),
            Span::styled(format!("{}", sim.dir.display()), STYLE_ACCENT),
        ]));
    }
}

impl<F: Flavor> StatefulWidget for &SimulationDetail<'_, F> {
    type State = SimulationDetailState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        let block = self.block();

        let Some(sim) = self.sim else {
            Paragraph::new(Text::raw("Select a simulation to display."))
                .wrap(Wrap { trim: false })
                .block(block)
                .render(area, buf);
            return;
        };

        let mut lines = Vec::with_capacity(10);

        SimulationDetail::<F>::submission_state(sim, &mut lines);

        SimulationDetail::<F>::general_lines(sim, &mut lines);

        lines.push(Line::default());

        F::detail_lines(self.project, &sim.params, &mut lines);

        state.scrollbar = state.scrollbar.content_length(lines.len());

        // NOTE: stop panning once the longest line is fully visible.
        let max_width = lines.iter().map(Line::width).max().unwrap_or(0);
        let max_left = u16::try_from(max_width)
            .unwrap_or(u16::MAX)
            .saturating_sub(block.inner(area).width);
        state.left = state.left.min(max_left);

        Paragraph::new(lines)
            .scroll((
                u16::try_from(state.scrollbar.get_position()).unwrap_or(0),
                state.left,
            ))
            .block(block)
            .render(area, buf);

        let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight);

        StatefulWidget::render(scrollbar, area, buf, &mut state.scrollbar);
    }
}

pub const fn bool_to_human(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}
