//! The floating button, the dialog and the ticket list.

use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use egui::{
    Align2, Area, Color32, Context, Event, Frame, Id, InnerResponse, Key, KeyboardShortcut,
    Modifiers, Order, Rect, RichText, ScrollArea, Sense, Stroke, TextureHandle, Ui, Window, vec2,
};

use crate::{
    config::{Config, GithubMethod, GitlabMethod},
    lock,
    picker::{Mode, Picker, Selection, widget_id},
    screenshot, send,
    store::{self, Loaded, Store},
    ticket::{self, ELEMENT_IMAGE, Status, Ticket, WINDOW_IMAGE},
};

/// How often the open list looks for changes made by an agent.
const RELOAD_INTERVAL: Duration = Duration::from_secs(2);
const TOAST_TIME: Duration = Duration::from_secs(5);

struct Draft {
    serial: u64,
    selection: Selection,
    kind: usize,
    comment: String,
    preview: Option<TextureHandle>,
    images: Option<(image::RgbaImage, image::RgbaImage)>,
    focus: bool,
}

enum Action {
    Pick,
    TogglePanel,
    Save { pick_next: bool },
    Discard,
    CopyPrompt(Vec<(PathBuf, Ticket)>),
    SetStatus(PathBuf, Status),
    Github(PathBuf, Ticket),
    Gitlab(PathBuf, Ticket),
    Webhook(PathBuf, Ticket),
}

struct Toast {
    text: String,
    error: bool,
    since: Instant,
}

pub(crate) struct UiState {
    config: Arc<Config>,
    store: Store,
    loaded: Loaded,
    loaded_at: Option<Instant>,
    draft: Option<Draft>,
    last_kind: usize,
    panel_open: bool,
    show_closed: bool,
    toast: Option<Toast>,
    jobs: Vec<JoinHandle<()>>,
    results: (Sender<JobResult>, Receiver<JobResult>),
}

type JobResult = Result<String, String>;

impl UiState {
    pub fn new(config: Arc<Config>) -> Self {
        Self {
            store: Store::new(config.ticket_dir()),
            config,
            loaded: Loaded::default(),
            loaded_at: None,
            draft: None,
            last_kind: 0,
            panel_open: false,
            show_closed: false,
            toast: None,
            jobs: Vec::new(),
            results: channel(),
        }
    }

    pub fn show(&mut self, ctx: &Context, picker: &Mutex<Picker>) {
        self.poll(ctx);
        let mode = {
            let mut picker = lock(picker);
            picker.own_viewport = ctx.viewport_id();
            picker.check_screenshot(ctx);
            if picker.mode == Mode::Composing && self.draft.is_none() {
                self.draft = Some(self.new_draft(ctx, &picker.selection));
            }
            picker.mode
        };

        // No lock is held from here on: creating widgets calls back into the picker.
        let mut actions = Vec::new();
        let mut shown = Vec::new();
        if !matches!(mode, Mode::Capturing { .. }) {
            if self.panel_open {
                self.paint_pins(ctx);
                shown.push(self.panel(ctx, &mut actions));
            }
            if self.config.show_button {
                shown.push(self.button(ctx, mode, &mut actions));
            }
            if let Some(draft) = &mut self.draft {
                shown.push(dialog(ctx, &self.config, draft, &mut actions));
            }
            if mode == Mode::Picking {
                hint(ctx);
            }
            self.show_toast(ctx);
        }

        {
            let mut picker = lock(picker);
            picker.own_layers.clear();
            picker.own_rects.clear();
            for response in shown.into_iter().flatten() {
                picker.own_layers.push(response.layer_id);
                picker.own_rects.push(response.rect);
            }
        }
        for action in actions {
            self.apply(ctx, picker, action);
        }
    }

    fn poll(&mut self, ctx: &Context) {
        while let Ok(result) = self.results.1.try_recv() {
            self.notify(result);
            self.loaded_at = None;
        }
        self.jobs.retain(|job| !job.is_finished());
        let due = self
            .loaded_at
            .is_none_or(|at| self.panel_open && at.elapsed() >= RELOAD_INTERVAL);
        if due {
            self.loaded = self.store.load();
            self.loaded_at = Some(Instant::now());
        }
        if self.panel_open {
            ctx.request_repaint_after(RELOAD_INTERVAL);
        }
    }

    fn notify(&mut self, result: JobResult) {
        let (text, error) = match result {
            Ok(text) => (text, false),
            Err(text) => (text, true),
        };
        self.toast = Some(Toast {
            text,
            error,
            since: Instant::now(),
        });
    }

    fn new_draft(&self, ctx: &Context, selection: &Selection) -> Draft {
        let mut selection = selection.clone();
        let mut rects: Vec<Rect> = selection
            .picked
            .iter()
            .filter(|p| p.viewport == selection.viewport)
            .map(|p| p.rect)
            .collect();
        if let Some(area) = selection.area {
            rects = vec![area];
        }
        let images = selection.screenshot.take().map(|shot| {
            let scale = shot.resolution()[0] as f32 / selection.window.width.max(1.0) as f32;
            screenshot::render(&shot, scale, &rects)
        });
        let preview = images.as_ref().map(|(_, element)| {
            let size = [element.width() as usize, element.height() as usize];
            let image = egui::ColorImage::from_rgba_unmultiplied(size, element.as_raw());
            ctx.load_texture("egui_clicket_preview", image, Default::default())
        });
        Draft {
            serial: ctx.cumulative_frame_nr(),
            selection,
            kind: self
                .last_kind
                .min(self.config.kinds.len().saturating_sub(1)),
            comment: String::new(),
            preview,
            images,
            focus: true,
        }
    }

    fn button(
        &self,
        ctx: &Context,
        mode: Mode,
        actions: &mut Vec<Action>,
    ) -> Option<egui::Response> {
        let open = self
            .loaded
            .tickets
            .iter()
            .filter(|(_, t)| t.status.is_open())
            .count();
        let window = ctx.viewport_rect();
        let mut toggle_panel = false;
        let InnerResponse { response, .. } = Area::new(Id::unique("egui_clicket_button"))
            .order(Order::Tooltip)
            .pivot(Align2::RIGHT_BOTTOM)
            .default_pos(window.right_bottom() - vec2(16.0, 40.0))
            .movable(true)
            .constrain(true)
            .show(ctx, |ui| {
                Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let picking = mode == Mode::Picking;
                        let pick = ui
                            .add_enabled(
                                self.draft.is_none(),
                                egui::Button::selectable(picking, "Feedback"),
                            )
                            .on_hover_text(format!(
                                "Pick an element and comment on it ({})",
                                self.config.shortcut
                            ));
                        if pick.clicked() {
                            actions.push(Action::Pick);
                        }
                        toggle_panel = ui
                            .selectable_label(self.panel_open, format!("{open} open"))
                            .on_hover_text("Show tickets")
                            .clicked();
                    });
                });
            });
        if toggle_panel {
            actions.push(Action::TogglePanel);
        }
        Some(response)
    }

    fn panel(&mut self, ctx: &Context, actions: &mut Vec<Action>) -> Option<egui::Response> {
        let mut open = self.panel_open;
        let show_closed = &mut self.show_closed;
        let loaded = &self.loaded;
        let config = &self.config;
        let window = Window::new("Feedback tickets")
            .id(Id::unique("egui_clicket_panel"))
            .order(Order::Tooltip)
            .open(&mut open)
            .default_width(380.0)
            .default_pos(ctx.viewport_rect().center_top() + vec2(0.0, 80.0))
            .show(ctx, |ui| {
                let unfinished: Vec<_> = loaded
                    .tickets
                    .iter()
                    .filter(|(_, t)| t.status.is_open())
                    .cloned()
                    .collect();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !unfinished.is_empty(),
                            egui::Button::new("Copy open tickets for agent"),
                        )
                        .clicked()
                    {
                        actions.push(Action::CopyPrompt(unfinished));
                    }
                    ui.checkbox(show_closed, "Show finished");
                });
                for error in &loaded.errors {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }
                ui.separator();
                let visible: Vec<_> = loaded
                    .tickets
                    .iter()
                    .rev()
                    .filter(|(_, t)| *show_closed || t.status.is_open())
                    .collect();
                if visible.is_empty() {
                    ui.weak("Nothing here yet.");
                }
                ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    for (dir, ticket) in visible {
                        ticket_row(ui, config, dir, ticket, actions);
                    }
                });
            });
        self.panel_open = open;
        window.map(|w| w.response)
    }

    /// Number the elements of unfinished tickets that are on screen right now.
    fn paint_pins(&self, ctx: &Context) {
        let rects: std::collections::HashMap<String, Rect> = ctx.viewport(|v| {
            v.prev_pass
                .widgets
                .layers()
                .flat_map(|(_, widgets)| widgets)
                .map(|w| (widget_id(w.id), w.interact_rect))
                .collect()
        });
        let painter = ctx.debug_painter();
        for (_, ticket) in &self.loaded.tickets {
            if !ticket.status.is_open() && !self.show_closed {
                continue;
            }
            for element in &ticket.elements {
                let Some(rect) = rects.get(&element.widget_id).filter(|r| r.is_positive()) else {
                    continue;
                };
                let color = status_color(ticket.status);
                let center = rect.right_top();
                painter.circle(center, 9.0, color, Stroke::new(1.0, Color32::WHITE));
                painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    ticket.id,
                    egui::FontId::proportional(10.0),
                    Color32::WHITE,
                );
            }
        }
    }

    fn show_toast(&mut self, ctx: &Context) {
        let Some(toast) = &self.toast else { return };
        let Some(left) = TOAST_TIME.checked_sub(toast.since.elapsed()) else {
            self.toast = None;
            return;
        };
        ctx.request_repaint_after(left);
        Area::new(Id::unique("egui_clicket_toast"))
            .order(Order::Tooltip)
            .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -48.0))
            .interactable(false)
            .show(ctx, |ui| {
                // An area lays out new text in the width of the one before.
                ui.set_max_width(ctx.content_rect().width().min(480.0));
                Frame::popup(ui.style()).show(ui, |ui| {
                    if toast.error {
                        ui.colored_label(ui.visuals().error_fg_color, &toast.text);
                    } else {
                        ui.label(&toast.text);
                    }
                });
            });
    }

    fn apply(&mut self, ctx: &Context, picker: &Mutex<Picker>, action: Action) {
        match action {
            Action::Pick => {
                let mut picker = lock(picker);
                if picker.mode == Mode::Picking {
                    picker.stop(ctx);
                } else {
                    picker.start(ctx);
                }
            }
            Action::TogglePanel => {
                self.panel_open = !self.panel_open;
                self.loaded_at = None;
            }
            Action::Discard => {
                self.draft = None;
                lock(picker).stop(ctx);
            }
            Action::Save { pick_next } => self.save(ctx, picker, pick_next),
            Action::CopyPrompt(tickets) => {
                ctx.copy_text(ticket::prompt(&tickets));
                self.notify(Ok(format!("Copied {} ticket(s)", tickets.len())));
            }
            Action::SetStatus(dir, status) => {
                if let Err(e) = store::update(&dir, |t| t.status = status) {
                    self.notify(Err(e));
                }
                self.loaded_at = None;
            }
            Action::Github(dir, ticket) => {
                let Some(github) = self.config.github.clone() else {
                    return;
                };
                match github.method {
                    GithubMethod::Browser => {
                        ctx.open_url(egui::OpenUrl::new_tab(send::github_url(&github, &ticket)))
                    }
                    GithubMethod::Gh => {
                        self.send(ctx, dir, move |_| send::github_cli(&github, &ticket))
                    }
                }
            }
            Action::Gitlab(dir, ticket) => {
                let Some(gitlab) = self.config.gitlab.clone() else {
                    return;
                };
                match gitlab.method {
                    GitlabMethod::Browser => match send::gitlab_url(&gitlab, &ticket) {
                        Ok(url) => ctx.open_url(egui::OpenUrl::new_tab(url)),
                        Err(e) => self.notify(Err(e)),
                    },
                    GitlabMethod::Glab => self.send(ctx, dir, move |dir| {
                        send::gitlab_cli("glab".as_ref(), &gitlab, &ticket, dir)
                    }),
                }
            }
            Action::Webhook(dir, ticket) => {
                let Some(webhook) = self.config.webhook.clone() else {
                    return;
                };
                self.send(ctx, dir, move |dir| send::webhook(&webhook, &ticket, dir));
            }
        }
    }

    fn save(&mut self, ctx: &Context, picker: &Mutex<Picker>, pick_next: bool) {
        let Some(draft) = &mut self.draft else { return };
        let mut elements: Vec<_> = draft
            .selection
            .picked
            .iter()
            .map(|p| p.element.clone())
            .collect();
        {
            let picker = lock(picker);
            for element in &mut elements {
                picker.add_code(element);
            }
        }
        let mut ticket = Ticket {
            kind: self
                .config
                .kinds
                .get(draft.kind)
                .cloned()
                .unwrap_or_else(|| "Feedback".into()),
            comment: draft.comment.trim().to_owned(),
            created: humantime::format_rfc3339_seconds(std::time::SystemTime::now()).to_string(),
            app: self.config.app.clone(),
            app_version: self.config.app_version.clone(),
            window: draft.selection.window.clone(),
            area: draft.selection.area.map(Into::into),
            elements,
            ..Default::default()
        };
        let dir = match self.store.create(&mut ticket) {
            Ok(dir) => dir,
            // Keep the dialog open, so the text is not lost.
            Err(e) => return self.notify(Err(e)),
        };
        let id = ticket.id;
        match draft.images.take() {
            Some((window, element)) => self.spawn(ctx, move || {
                window
                    .save(dir.join(WINDOW_IMAGE))
                    .and_then(|()| element.save(dir.join(ELEMENT_IMAGE)))
                    .map(|()| format!("Saved ticket #{id}"))
                    .map_err(|e| format!("Ticket #{id} is saved, but its screenshot is not: {e}"))
            }),
            None => self.notify(Ok(format!("Saved ticket #{id} without a screenshot"))),
        }
        self.last_kind = self.draft.take().map_or(0, |d| d.kind);
        self.loaded_at = None;
        let mut picker = lock(picker);
        if pick_next {
            picker.start(ctx);
        } else {
            picker.stop(ctx);
        }
    }

    fn send(
        &mut self,
        ctx: &Context,
        dir: PathBuf,
        job: impl FnOnce(&std::path::Path) -> JobResult + Send + 'static,
    ) {
        self.spawn(ctx, move || {
            let target = job(&dir)?;
            store::update(&dir, |t| t.sent_to.push(target.clone()))?;
            Ok(format!("Sent: {target}"))
        });
    }

    fn spawn(&mut self, ctx: &Context, job: impl FnOnce() -> JobResult + Send + 'static) {
        let sender = self.results.0.clone();
        let ctx = ctx.clone();
        self.jobs.push(std::thread::spawn(move || {
            // The receiver is only gone when the app is closing.
            let _ = sender.send(job());
            ctx.request_repaint();
        }));
    }
}

impl Drop for UiState {
    /// Closing the app right after saving must not cut a screenshot in half.
    fn drop(&mut self) {
        for job in self.jobs.drain(..) {
            let _ = job.join();
        }
    }
}

fn dialog(
    ctx: &Context,
    config: &Config,
    draft: &mut Draft,
    actions: &mut Vec<Action>,
) -> Option<egui::Response> {
    let near = draft
        .selection
        .picked
        .first()
        .filter(|p| p.viewport == ctx.viewport_id())
        .map_or(ctx.viewport_rect().center(), |p| {
            p.rect.left_bottom() + vec2(0.0, 12.0)
        });
    let window = Window::new("New feedback")
        // A new id per ticket, so each dialog opens next to its element.
        .id(Id::unique(("egui_clicket_dialog", draft.serial)))
        .order(Order::Tooltip)
        .collapsible(false)
        .resizable(false)
        .default_width(340.0)
        .default_pos(near)
        .show(ctx, |ui| {
            for picked in &draft.selection.picked {
                let element = &picked.element;
                ui.label(RichText::new(element.title()).strong());
                match element.main_source() {
                    Some(s) => ui.weak(format!("{}:{}", s.file, s.line)),
                    None => ui.weak("source line unknown"),
                };
            }
            if let Some(preview) = &draft.preview {
                ui.add(
                    egui::Image::new(preview)
                        .max_size(vec2(340.0, 140.0))
                        .corner_radius(3.0),
                );
            } else {
                ui.weak("No screenshot available");
            }
            ui.horizontal(|ui| {
                for (i, kind) in config.kinds.iter().enumerate() {
                    if ui.selectable_value(&mut draft.kind, i, kind).clicked() {
                        draft.focus = true; // go on typing
                    }
                }
            });
            let text_id = ui.scope_id().with("comment");
            let (mut save, mut next) = take_enter(ui, text_id);
            let text = egui::TextEdit::multiline(&mut draft.comment)
                .id(text_id)
                .hint_text("What should change?")
                .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
                .desired_rows(3)
                .desired_width(f32::INFINITY)
                .show(ui);
            fill_empty_last_row(ui.ctx(), text_id, &text.galley);
            if std::mem::take(&mut draft.focus) {
                ui.memory_mut(|m| m.request_focus(text_id));
            }
            let ready = !draft.comment.trim().is_empty();
            let mut discard = false;
            ui.horizontal(|ui| {
                let command = ui.ctx().format_modifiers(Modifiers::COMMAND);
                save |= ui
                    .add_enabled(ready, egui::Button::new("Save"))
                    .on_hover_text("Enter")
                    .clicked();
                next |= ui
                    .add_enabled(ready, egui::Button::new("Save & pick next"))
                    .on_hover_text(format!("{command}+Enter"))
                    .clicked();
                discard = ui.button("Discard").clicked();
            });
            ui.weak("Enter saves, Shift+Enter starts a new line");
            if ready && (save || next) {
                actions.push(Action::Save { pick_next: next });
            } else if discard {
                actions.push(Action::Discard);
            }
        });
    // Typing a comment must not trigger the app's own shortcuts. We run before the
    // app does, so it never sees these events.
    if ctx.egui_wants_keyboard_input() {
        ctx.input_mut(|i| {
            i.events
                .retain(|e| !matches!(e, Event::Key { .. } | Event::Text(_) | Event::Paste(_)));
        });
    }
    window.map(|w| w.response)
}

/// Enter in the comment field saves, with Command it also picks the next element.
/// Shift+Enter is left for the field, which starts a new line.
fn take_enter(ui: &Ui, text_id: Id) -> (bool, bool) {
    let (mut save, mut next) = (false, false);
    if ui.memory(|m| m.has_focus(text_id)) {
        ui.input_mut(|i| {
            i.events.retain(|event| {
                let Event::Key {
                    key: Key::Enter,
                    pressed: true,
                    modifiers,
                    ..
                } = event
                else {
                    return true;
                };
                next |= modifiers.command;
                save |= !modifiers.command && !modifiers.shift;
                modifiers.shift && !modifiers.command
            });
        });
    }
    (save, next)
}

/// Give the empty row after a final new line one character in the accessibility
/// tree. Without it, AccessKit aborts the whole app on macOS when an accessibility
/// client asks what is at the end of the row above:
/// <https://github.com/AccessKit/accesskit/issues/836>
fn fill_empty_last_row(ctx: &Context, text_id: Id, galley: &egui::Galley) {
    let last = galley.rows.len().saturating_sub(1);
    if last == 0 || !galley.rows[last].glyphs.is_empty() {
        return;
    }
    // The id egui gives the text run of a row.
    let run = text_id.with(last).with(0_usize);
    ctx.accesskit_node_builder(run, |node| {
        node.set_value("\n");
        node.set_character_lengths([1]);
        node.set_character_positions([0.0]);
        node.set_character_widths([0.0]);
    });
}

/// Explains the controls. Clicks go through to what is below.
fn hint(ctx: &Context) {
    Area::new(Id::unique("egui_clicket_hint"))
        .order(Order::Tooltip)
        .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -12.0))
        .interactable(false)
        .show(ctx, |ui| {
            Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(
                    "Click an element · Shift+click: several · Drag: area · \
                     Up/Down: larger/smaller · Esc: cancel",
                );
            });
        });
}

fn ticket_row(
    ui: &mut Ui,
    config: &Config,
    dir: &std::path::Path,
    ticket: &Ticket,
    actions: &mut Vec<Action>,
) {
    let pair = || (dir.to_owned(), ticket.clone());
    ui.push_id(ticket.id, |ui| {
        ui.horizontal(|ui| {
            // As high as the header next to it, which is what the dot belongs to.
            let text = ui.text_style_height(&egui::TextStyle::Button);
            let spacing = ui.spacing();
            let height = spacing
                .interact_size
                .y
                .max(text + 2.0 * spacing.button_padding.y);
            let (dot, _) = ui.allocate_exact_size(vec2(10.0, height), Sense::hover());
            ui.painter()
                .circle_filled(dot.center(), 4.0, status_color(ticket.status));
            egui::CollapsingHeader::new(format!(
                "#{} {}: {}",
                ticket.id,
                ticket.kind,
                ticket.headline()
            ))
            .id_salt("ticket")
            .show(ui, |ui| {
                ui.label(&ticket.comment);
                if !ticket.note.is_empty() {
                    ui.label(RichText::new(format!("Answer: {}", ticket.note)).italics());
                }
                for element in &ticket.elements {
                    let place = element
                        .main_source()
                        .map(|s| format!("  {}:{}", s.file, s.line))
                        .unwrap_or_default();
                    ui.weak(format!("{}{place}", element.title()));
                }
                for target in &ticket.sent_to {
                    ui.weak(format!("Sent: {target}"));
                }
                ui.horizontal_wrapped(|ui| {
                    for status in Status::ALL {
                        if ui
                            .selectable_label(ticket.status == status, status.label())
                            .clicked()
                        {
                            actions.push(Action::SetStatus(dir.to_owned(), status));
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Copy for agent").clicked() {
                        actions.push(Action::CopyPrompt(vec![pair()]));
                    }
                    if let Some(github) = &config.github {
                        let label = match github.method {
                            GithubMethod::Browser => "Open as GitHub issue",
                            GithubMethod::Gh => "Create GitHub issue",
                        };
                        if ui.button(label).on_hover_text(&github.repo).clicked() {
                            let (dir, ticket) = pair();
                            actions.push(Action::Github(dir, ticket));
                        }
                    }
                    if let Some(gitlab) = &config.gitlab {
                        let label = match gitlab.method {
                            GitlabMethod::Browser => "Open as GitLab issue",
                            GitlabMethod::Glab => "Create GitLab issue",
                        };
                        let target = format!("{}\n{}", gitlab.project, gitlab.url);
                        if ui.button(label).on_hover_text(target).clicked() {
                            let (dir, ticket) = pair();
                            actions.push(Action::Gitlab(dir, ticket));
                        }
                    }
                    if let Some(webhook) = &config.webhook
                        && ui
                            .button("Send to server")
                            .on_hover_text(&webhook.url)
                            .clicked()
                    {
                        let (dir, ticket) = pair();
                        actions.push(Action::Webhook(dir, ticket));
                    }
                });
            });
        });
    });
}

fn status_color(status: Status) -> Color32 {
    match status {
        Status::Open => Color32::from_rgb(255, 92, 53),
        Status::InProgress => Color32::from_rgb(52, 120, 220),
        Status::Done => Color32::from_rgb(40, 150, 80),
        Status::WontDo => Color32::from_gray(120),
    }
}
