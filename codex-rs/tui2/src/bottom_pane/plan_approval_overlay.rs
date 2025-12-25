use std::cell::RefCell;

use crate::app_event::AppEvent;
use crate::app_event_sender::AppEventSender;
use crate::bottom_pane::BottomPaneView;
use crate::bottom_pane::CancellationEvent;
use crate::key_hint;
use crate::render::renderable::Renderable;
use codex_core::protocol::Op;
use codex_protocol::plan_tool::PlanDecision;
use codex_protocol::plan_tool::PlanItemArg;
use codex_protocol::plan_tool::StepStatus;
use crossterm::event::KeyCode;
use crossterm::event::KeyEvent;
use crossterm::event::KeyModifiers;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::text::Span;
use ratatui::widgets::Clear;
use ratatui::widgets::Paragraph;
use ratatui::widgets::StatefulWidgetRef;
use ratatui::widgets::Widget;
use ratatui::widgets::Wrap;

use super::textarea::TextArea;
use super::textarea::TextAreaState;

/// Tracks whether the user is viewing the plan or providing feedback.
enum ViewMode {
    /// Viewing plan, can approve/feedback/reject
    PlanView,
    /// Typing feedback message
    FeedbackInput,
}

/// Modal overlay for approving or providing feedback on a proposed plan.
pub(crate) struct PlanApprovalOverlay {
    plan_id: String,
    plan: Vec<PlanItemArg>,
    summary: Option<String>,
    app_event_tx: AppEventSender,
    mode: ViewMode,
    textarea: TextArea,
    textarea_state: RefCell<TextAreaState>,
    complete: bool,
}

impl PlanApprovalOverlay {
    pub fn new(
        plan_id: String,
        plan: Vec<PlanItemArg>,
        summary: Option<String>,
        app_event_tx: AppEventSender,
    ) -> Self {
        Self {
            plan_id,
            plan,
            summary,
            app_event_tx,
            mode: ViewMode::PlanView,
            textarea: TextArea::new(),
            textarea_state: RefCell::new(TextAreaState::default()),
            complete: false,
        }
    }

    fn approve(&mut self) {
        self.app_event_tx.send(AppEvent::CodexOp(Op::PlanApproval {
            plan_id: self.plan_id.clone(),
            decision: PlanDecision::Approved,
        }));
        self.complete = true;
    }

    fn reject(&mut self) {
        self.app_event_tx.send(AppEvent::CodexOp(Op::PlanApproval {
            plan_id: self.plan_id.clone(),
            decision: PlanDecision::Rejected,
        }));
        self.complete = true;
    }

    fn submit_feedback(&mut self) {
        let message = self.textarea.text().trim().to_string();
        if message.is_empty() {
            // If empty feedback, just go back to plan view
            self.mode = ViewMode::PlanView;
            return;
        }
        self.app_event_tx.send(AppEvent::CodexOp(Op::PlanApproval {
            plan_id: self.plan_id.clone(),
            decision: PlanDecision::Feedback { message },
        }));
        self.complete = true;
    }

    fn start_feedback_mode(&mut self) {
        self.mode = ViewMode::FeedbackInput;
    }
}

impl BottomPaneView for PlanApprovalOverlay {
    fn handle_key_event(&mut self, key_event: KeyEvent) {
        match &self.mode {
            ViewMode::PlanView => match key_event {
                KeyEvent {
                    code: KeyCode::Char('y'),
                    ..
                }
                | KeyEvent {
                    code: KeyCode::Enter,
                    modifiers: KeyModifiers::NONE,
                    ..
                } => {
                    self.approve();
                }
                KeyEvent {
                    code: KeyCode::Char('f'),
                    ..
                } => {
                    self.start_feedback_mode();
                }
                KeyEvent {
                    code: KeyCode::Char('n'),
                    ..
                }
                | KeyEvent {
                    code: KeyCode::Esc, ..
                } => {
                    self.reject();
                }
                _ => {}
            },
            ViewMode::FeedbackInput => match key_event {
                KeyEvent {
                    code: KeyCode::Esc, ..
                } => {
                    self.mode = ViewMode::PlanView;
                }
                KeyEvent {
                    code: KeyCode::Enter,
                    modifiers: KeyModifiers::NONE,
                    ..
                } => {
                    self.submit_feedback();
                }
                KeyEvent {
                    code: KeyCode::Enter,
                    ..
                } => {
                    self.textarea.input(key_event);
                }
                other => {
                    self.textarea.input(other);
                }
            },
        }
    }

    fn on_ctrl_c(&mut self) -> CancellationEvent {
        self.reject();
        CancellationEvent::Handled
    }

    fn is_complete(&self) -> bool {
        self.complete
    }

    fn handle_paste(&mut self, pasted: String) -> bool {
        if matches!(self.mode, ViewMode::FeedbackInput) && !pasted.is_empty() {
            self.textarea.insert_str(&pasted);
            true
        } else {
            false
        }
    }
}

impl Renderable for PlanApprovalOverlay {
    fn desired_height(&self, width: u16) -> u16 {
        match &self.mode {
            ViewMode::PlanView => {
                // Title + blank + summary + blank + plan steps + blank + hint
                let summary_lines = if self.summary.is_some() { 2 } else { 0 };
                let plan_lines = self.plan.len() as u16;
                3 + summary_lines + plan_lines + 3
            }
            ViewMode::FeedbackInput => {
                // Title + blank + textarea + blank + hint
                let textarea_height = self.textarea.desired_height(width.saturating_sub(4)).clamp(1, 6);
                1 + 1 + textarea_height + 2 + 1
            }
        }
    }

    fn cursor_pos(&self, area: Rect) -> Option<(u16, u16)> {
        if !matches!(self.mode, ViewMode::FeedbackInput) {
            return None;
        }
        if area.height < 4 || area.width <= 4 {
            return None;
        }
        let textarea_height = self.textarea.desired_height(area.width.saturating_sub(4)).clamp(1, 6);
        let textarea_rect = Rect {
            x: area.x.saturating_add(2),
            y: area.y.saturating_add(2),
            width: area.width.saturating_sub(4),
            height: textarea_height,
        };
        let state = *self.textarea_state.borrow();
        self.textarea.cursor_pos_with_state(textarea_rect, state)
    }

    fn render(&self, area: Rect, buf: &mut Buffer) {
        if area.height == 0 || area.width == 0 {
            return;
        }

        match &self.mode {
            ViewMode::PlanView => self.render_plan_view(area, buf),
            ViewMode::FeedbackInput => self.render_feedback_view(area, buf),
        }
    }
}

impl PlanApprovalOverlay {
    fn render_plan_view(&self, area: Rect, buf: &mut Buffer) {
        let mut y = area.y;

        // Title
        let title_line = Line::from(vec![
            gutter(),
            "Review Proposed Plan".bold(),
        ]);
        Paragraph::new(title_line).render(
            Rect {
                x: area.x,
                y,
                width: area.width,
                height: 1,
            },
            buf,
        );
        y = y.saturating_add(1);

        // Blank line
        Paragraph::new(Line::from(vec![gutter()])).render(
            Rect {
                x: area.x,
                y,
                width: area.width,
                height: 1,
            },
            buf,
        );
        y = y.saturating_add(1);

        // Summary if present
        if let Some(summary) = &self.summary {
            let summary_line = Line::from(vec![
                gutter(),
                "Summary: ".dim(),
                summary.clone().into(),
            ]);
            Paragraph::new(summary_line).wrap(Wrap { trim: false }).render(
                Rect {
                    x: area.x,
                    y,
                    width: area.width,
                    height: 1,
                },
                buf,
            );
            y = y.saturating_add(1);

            // Blank line after summary
            Paragraph::new(Line::from(vec![gutter()])).render(
                Rect {
                    x: area.x,
                    y,
                    width: area.width,
                    height: 1,
                },
                buf,
            );
            y = y.saturating_add(1);
        }

        // Plan steps
        for (i, item) in self.plan.iter().enumerate() {
            let status_icon = match item.status {
                StepStatus::Pending => "○".dim(),
                StepStatus::InProgress => "◐".cyan(),
                StepStatus::Completed => "●".green(),
            };
            let step_line = Line::from(vec![
                gutter(),
                format!("{}. ", i + 1).dim(),
                status_icon,
                " ".into(),
                item.step.clone().into(),
            ]);
            Paragraph::new(step_line).wrap(Wrap { trim: false }).render(
                Rect {
                    x: area.x,
                    y,
                    width: area.width,
                    height: 1,
                },
                buf,
            );
            y = y.saturating_add(1);
        }

        // Blank line
        y = y.saturating_add(1);

        // Options hint
        let esc_span: Span<'static> = key_hint::plain(KeyCode::Esc).into();
        let hint_line = Line::from(vec![
            gutter(),
            "[".dim(),
            "y".bold().green(),
            "] Approve  [".dim(),
            "f".bold().yellow(),
            "] Feedback  [".dim(),
            "n".bold().red(),
            "/".dim(),
            esc_span.bold().red(),
            "] Reject".dim(),
        ]);
        Paragraph::new(hint_line).render(
            Rect {
                x: area.x,
                y,
                width: area.width,
                height: 1,
            },
            buf,
        );
    }

    fn render_feedback_view(&self, area: Rect, buf: &mut Buffer) {
        let mut y = area.y;

        // Title
        let title_line = Line::from(vec![
            gutter(),
            "Provide feedback on the plan".bold(),
        ]);
        Paragraph::new(title_line).render(
            Rect {
                x: area.x,
                y,
                width: area.width,
                height: 1,
            },
            buf,
        );
        y = y.saturating_add(1);

        // Blank line
        Paragraph::new(Line::from(vec![gutter()])).render(
            Rect {
                x: area.x,
                y,
                width: area.width,
                height: 1,
            },
            buf,
        );
        y = y.saturating_add(1);

        // Textarea
        let textarea_height = self.textarea.desired_height(area.width.saturating_sub(4)).clamp(1, 6);
        if area.width > 4 {
            // Render gutter for each textarea row
            for row in 0..textarea_height {
                Paragraph::new(Line::from(vec![gutter()])).render(
                    Rect {
                        x: area.x,
                        y: y.saturating_add(row),
                        width: 2,
                        height: 1,
                    },
                    buf,
                );
            }

            let textarea_rect = Rect {
                x: area.x.saturating_add(2),
                y,
                width: area.width.saturating_sub(4),
                height: textarea_height,
            };
            Clear.render(textarea_rect, buf);
            let mut state = self.textarea_state.borrow_mut();
            StatefulWidgetRef::render_ref(&(&self.textarea), textarea_rect, buf, &mut state);
            if self.textarea.text().is_empty() {
                Paragraph::new(Line::from("Describe what should change...".dim())).render(textarea_rect, buf);
            }
        }
        y = y.saturating_add(textarea_height);

        // Blank line
        y = y.saturating_add(1);

        // Hint
        let enter_span: Span<'static> = key_hint::plain(KeyCode::Enter).into();
        let esc_span: Span<'static> = key_hint::plain(KeyCode::Esc).into();
        let hint_line = Line::from(vec![
            gutter(),
            "Press ".dim(),
            enter_span,
            " to submit, ".dim(),
            esc_span,
            " to go back".dim(),
        ]);
        if y < area.y.saturating_add(area.height) {
            Paragraph::new(hint_line).render(
                Rect {
                    x: area.x,
                    y,
                    width: area.width,
                    height: 1,
                },
                buf,
            );
        }
    }
}

fn gutter() -> Span<'static> {
    "▌ ".cyan()
}
