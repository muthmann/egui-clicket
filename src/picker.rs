//! Finding out what was clicked, without the app noticing the click.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};

use egui::{
    Color32, ColorImage, Context, CursorIcon, Event, Id, Key, KeyboardShortcut, LayerId,
    PointerButton, Pos2, Rect, Stroke, StrokeKind, ViewportCommand, ViewportId, WidgetRect,
    accesskit::{Node, NodeId, Role},
};

use crate::{
    config::Config,
    lock,
    source::SourceFilter,
    ticket::{self, ContextEntry, Element, Source, shorten},
};

const ACCENT: Color32 = Color32::from_rgb(255, 92, 53);
/// Moving further than this between press and release marks an area.
const DRAG_THRESHOLD: f32 = 6.0;
/// Some backends never answer a screenshot request.
const SCREENSHOT_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_TEXTS: usize = 8;
const MAX_AREA_ELEMENTS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mode {
    Idle,
    Picking,
    /// Waiting for a screenshot. Nothing of ours is drawn meanwhile.
    Capturing {
        since: Instant,
        requested: bool,
    },
    /// The dialog is open.
    Composing,
}

/// One widget under the pointer.
#[derive(Clone, Debug)]
struct Candidate {
    id: Id,
    rect: Rect,
    enabled: bool,
    clickable: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Picked {
    id: Id,
    pub viewport: ViewportId,
    pub rect: Rect,
    pub element: Element,
}

#[derive(Clone, Copy, Debug)]
enum Click {
    Press(Pos2),
    Release { pos: Pos2, add: bool },
}

/// What the dialog needs to write a ticket.
#[derive(Clone, Debug, Default)]
pub(crate) struct Selection {
    pub picked: Vec<Picked>,
    pub area: Option<Rect>,
    pub viewport: ViewportId,
    pub window: ticket::Window,
    pub screenshot: Option<Arc<ColorImage>>,
    /// What the app added. `None` until it was asked.
    pub context: Option<Vec<ContextEntry>>,
}

pub(crate) struct Picker {
    /// While this is off, every event belongs to the app.
    pub enabled: bool,
    pub mode: Mode,
    pub selection: Selection,
    /// Delivers the screenshot of the current capture. Every capture gets a new
    /// channel, so a late answer to an abandoned one is dropped.
    screenshot: Option<Receiver<Arc<ColorImage>>>,
    /// Layers and rectangles of our own UI, which can be clicked while picking.
    pub own_layers: Vec<LayerId>,
    pub own_rects: Vec<Rect>,
    pub own_viewport: ViewportId,

    filter: SourceFilter,
    pub shortcut: KeyboardShortcut,
    sources: HashMap<Id, Vec<Source>>,
    nodes: HashMap<NodeId, Node>,
    /// Smallest first.
    candidates: Vec<Candidate>,
    hovered_viewport: ViewportId,
    /// How far the arrow keys moved up from the smallest candidate.
    level: usize,
    clicks: Vec<(ViewportId, Click)>,
    press: Option<(ViewportId, Pos2, Vec<Candidate>)>,

    we_enabled_accesskit: bool,
    accesskit_was_on: bool,
}

impl Picker {
    pub fn new(config: &Config) -> Self {
        let shortcut = config.parse_shortcut().unwrap_or_else(|e| {
            eprintln!("egui-clicket: {e}, using Cmd+Shift+F");
            Config::default()
                .parse_shortcut()
                .expect("default shortcut is valid")
        });
        Self {
            enabled: true,
            mode: Mode::Idle,
            selection: Selection::default(),
            screenshot: None,
            own_layers: Vec::new(),
            own_rects: Vec::new(),
            own_viewport: ViewportId::ROOT,
            filter: SourceFilter::new(&config.project_root, &config.helper_files),
            shortcut,
            sources: HashMap::new(),
            nodes: HashMap::new(),
            candidates: Vec::new(),
            hovered_viewport: ViewportId::ROOT,
            level: 0,
            clicks: Vec::new(),
            press: None,
            we_enabled_accesskit: false,
            accesskit_was_on: false,
        }
    }

    pub fn start(&mut self, ctx: &Context) {
        if !self.enabled {
            return;
        }
        self.mode = Mode::Picking;
        self.selection = Selection::default();
        self.sources.clear();
        self.nodes.clear();
        self.candidates.clear();
        self.clicks.clear();
        self.press = None;
        self.level = 0;
        // Roles and texts come from egui's accessibility tree.
        self.we_enabled_accesskit = true;
        ctx.enable_accesskit();
        repaint_all(ctx);
    }

    pub fn stop(&mut self, ctx: &Context) {
        self.mode = Mode::Idle;
        self.selection = Selection::default();
        self.screenshot = None;
        self.release_accesskit(ctx);
        repaint_all(ctx);
    }

    /// Leave accessibility as we found it: a screen reader may be using it.
    fn release_accesskit(&self, ctx: &Context) {
        if self.we_enabled_accesskit && !self.accesskit_was_on {
            ctx.disable_accesskit();
        }
    }

    /// Something was picked, and the app was not asked for its part yet.
    pub fn wants_context(&self) -> bool {
        matches!(self.mode, Mode::Capturing { .. }) && self.selection.context.is_none()
    }

    pub fn add_code(&self, element: &mut Element) {
        self.filter.add_code(&mut element.source);
    }

    /// Open the dialog once the picture is there, or without one if none arrives.
    pub fn check_screenshot(&mut self, ctx: &Context) {
        if let Mode::Capturing { since, .. } = self.mode {
            let image = self.screenshot.as_ref().and_then(|s| s.try_recv().ok());
            if image.is_some() {
                self.selection.screenshot = image;
                self.compose(ctx);
            } else if since.elapsed() > SCREENSHOT_TIMEOUT {
                self.compose(ctx);
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
    }

    fn compose(&mut self, ctx: &Context) {
        self.mode = Mode::Composing;
        self.screenshot = None;
        self.release_accesskit(ctx);
        if self.selection.viewport != self.own_viewport {
            ctx.send_viewport_cmd_to(self.own_viewport, ViewportCommand::Focus);
        }
        repaint_all(ctx);
    }

    fn finish(&mut self, ctx: &Context, viewport: ViewportId) {
        self.selection.viewport = viewport;
        self.selection.window = ctx.input(|i| {
            let size = i.viewport_rect().size();
            ticket::Window {
                title: i.viewport().title.clone().unwrap_or_default(),
                width: size.x.into(),
                height: size.y.into(),
                pixels_per_point: i.pixels_per_point.into(),
                ..Default::default()
            }
        });
        self.selection.window.dark_mode = ctx.global_style().visuals.dark_mode;
        self.mode = Mode::Capturing {
            since: Instant::now(),
            requested: false,
        };
        repaint_all(ctx);
    }

    fn on_input(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        if !self.enabled {
            return;
        }
        let viewport = raw.viewport_id;
        let mut toggle = false;
        raw.events.retain(|event| match event {
            Event::Key {
                key,
                pressed: true,
                repeat,
                modifiers,
                ..
            } if *key == self.shortcut.logical_key
                && modifiers.matches_logically(self.shortcut.modifiers) =>
            {
                toggle |= !repeat;
                false
            }
            _ => true,
        });

        if toggle {
            match self.mode {
                Mode::Idle => self.start(ctx),
                Mode::Picking => self.stop(ctx),
                Mode::Capturing { .. } | Mode::Composing => {}
            }
        }
        if self.mode == Mode::Picking {
            self.take_picking_input(ctx, raw, viewport);
        }
    }

    /// Keep clicks and keys away from the app while picking. Pointer movement and
    /// scrolling pass through, so hovering looks as usual.
    fn take_picking_input(
        &mut self,
        ctx: &Context,
        raw: &mut egui::RawInput,
        viewport: ViewportId,
    ) {
        let on_own_ui = |pos: Pos2| {
            viewport == self.own_viewport && self.own_rects.iter().any(|r| r.contains(pos))
        };
        let mut cancel = false;
        let mut confirm = false;
        let mut level = self.level;
        let mut clicks = Vec::new();
        raw.events.retain(|event| match event {
            Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers,
            } => {
                if on_own_ui(*pos) {
                    return true;
                }
                if *button != PointerButton::Primary {
                    return !*pressed;
                }
                clicks.push(if *pressed {
                    Click::Press(*pos)
                } else {
                    Click::Release {
                        pos: *pos,
                        add: modifiers.shift,
                    }
                });
                // The app may still be waiting for a release from before.
                !*pressed && self.press.is_none() && clicks.len() == 1
            }
            Event::Key {
                key, pressed: true, ..
            } => {
                match key {
                    Key::Escape => cancel = true,
                    Key::Enter => confirm = true,
                    Key::ArrowUp => level += 1,
                    Key::ArrowDown => level = level.saturating_sub(1),
                    _ => {}
                }
                false
            }
            Event::Text(_) | Event::Paste(_) | Event::Copy | Event::Cut | Event::Ime(_) => false,
            Event::Touch { .. } => false,
            _ => true,
        });
        self.level = level.min(self.candidates.len().saturating_sub(1));
        self.clicks
            .extend(clicks.into_iter().map(|click| (viewport, click)));
        if cancel {
            self.stop(ctx);
        } else if confirm && !self.selection.picked.is_empty() {
            self.finish(ctx, viewport);
        }
    }

    fn on_end_pass(&mut self, ctx: &Context) {
        let viewport = ctx.viewport_id();
        match &mut self.mode {
            Mode::Picking => {
                self.update_candidates(ctx, viewport);
                self.apply_clicks(ctx, viewport);
                if self.mode == Mode::Picking {
                    self.paint(ctx, viewport);
                }
            }
            Mode::Capturing { requested, .. }
                if viewport == self.selection.viewport && !*requested =>
            {
                *requested = true;
                let (sender, receiver) = mpsc::channel();
                self.screenshot = Some(receiver);
                let context = ctx.clone();
                let dialog = self.own_viewport;
                ctx.request_screenshot(move |image| {
                    // The receiver is gone if we stopped waiting.
                    let _ = sender.send(image);
                    context.request_repaint_of(dialog);
                });
                ctx.request_repaint();
            }
            _ => {}
        }
    }

    fn update_candidates(&mut self, ctx: &Context, viewport: ViewportId) {
        if ctx.input(|i| i.pointer.hover_pos()).is_none() {
            if self.hovered_viewport == viewport {
                self.candidates.clear();
            }
            return;
        }
        let mut hits: Vec<WidgetRect> = ctx.viewport(|v| v.hits.contains_pointer.clone());
        if hits.iter().any(|w| self.own_layers.contains(&w.layer_id)) {
            hits.clear();
        }
        let mut candidates: Vec<Candidate> = hits
            .iter()
            .rev() // topmost first, which decides between equal sizes
            .map(|w| Candidate {
                id: w.id,
                // The visible part: scrolled content can be far larger.
                rect: w.rect.intersect(w.interact_rect),
                enabled: w.enabled,
                clickable: w.sense.senses_click() || w.sense.senses_drag(),
            })
            .filter(|c| c.rect.is_positive())
            .collect();
        candidates.sort_by(|a, b| a.rect.area().total_cmp(&b.rect.area()));
        // A widget and its wrapping `Ui` often share one rectangle.
        candidates.dedup_by(|next, kept| {
            let same = (next.rect.min - kept.rect.min).length() < 1.0
                && (next.rect.max - kept.rect.max).length() < 1.0;
            if same && self.quality(next) > self.quality(kept) {
                std::mem::swap(next, kept);
            }
            same
        });
        let smallest = |c: &[Candidate]| c.first().map(|c| c.id);
        if smallest(&candidates) != smallest(&self.candidates) {
            self.level = 0;
        }
        self.level = self.level.min(candidates.len().saturating_sub(1));
        self.candidates = candidates;
        self.hovered_viewport = viewport;
    }

    fn quality(&self, c: &Candidate) -> u8 {
        let node = self.nodes.get(&c.id.accesskit_id());
        let named = node.is_some_and(|n| !node_text(n).is_empty());
        let specific =
            node.is_some_and(|n| !matches!(n.role(), Role::Unknown | Role::GenericContainer));
        u8::from(named) * 4 + u8::from(specific) * 2 + u8::from(c.clickable)
    }

    fn apply_clicks(&mut self, ctx: &Context, viewport: ViewportId) {
        let (mine, other) = std::mem::take(&mut self.clicks)
            .into_iter()
            .partition(|(v, _)| *v == viewport);
        self.clicks = other;
        for (_, click) in mine {
            match click {
                Click::Press(pos) => self.press = Some((viewport, pos, self.candidates.clone())),
                Click::Release { pos, add } => {
                    let Some((press_viewport, start, under_start)) = self.press.take() else {
                        continue;
                    };
                    if press_viewport != viewport {
                        continue;
                    }
                    if start.distance(pos) > DRAG_THRESHOLD {
                        self.pick_area(ctx, viewport, Rect::from_two_pos(start, pos), &under_start);
                    } else if !self.pick_hovered(viewport) {
                        continue;
                    }
                    if !add && !self.selection.picked.is_empty() {
                        self.finish(ctx, viewport);
                        return;
                    }
                }
            }
        }
    }

    /// Returns `false` if there is nothing under the pointer.
    fn pick_hovered(&mut self, viewport: ViewportId) -> bool {
        let Some(candidate) = self.candidates.get(self.level).cloned() else {
            return false;
        };
        let picked = &mut self.selection.picked;
        if let Some(i) = picked
            .iter()
            .position(|p| p.id == candidate.id && p.viewport == viewport)
        {
            if picked.len() > 1 {
                picked.remove(i); // clicking again takes it back
            }
            return true;
        }
        let element = self.element(&candidate, &self.candidates[self.level + 1..]);
        self.selection.picked.push(Picked {
            id: candidate.id,
            viewport,
            rect: candidate.rect,
            element,
        });
        true
    }

    fn pick_area(
        &mut self,
        ctx: &Context,
        viewport: ViewportId,
        area: Rect,
        under_start: &[Candidate],
    ) {
        self.selection.area = Some(area);
        // The surrounding element comes first: it knows its source line.
        let mut found: Vec<Candidate> = under_start
            .iter()
            .find(|c| c.rect.contains_rect(area))
            .cloned()
            .into_iter()
            .collect();
        let layer = ctx.layer_id_at(area.center());
        let inside: Vec<Candidate> = ctx.viewport(|v| {
            layer
                .into_iter()
                .flat_map(|l| v.prev_pass.widgets.get_layer(l))
                // By centre: nobody hits the exact edges when dragging.
                .filter(|w| {
                    w.interact_rect.is_positive() && area.contains(w.interact_rect.center())
                })
                .filter(|w| w.interact_rect.area() < area.area())
                .map(|w| Candidate {
                    id: w.id,
                    rect: w.interact_rect,
                    enabled: w.enabled,
                    clickable: w.sense.senses_click(),
                })
                .collect()
        });
        found.extend(
            inside
                .into_iter()
                .filter(|c| c.clickable || self.quality(c) >= 4)
                .take(MAX_AREA_ELEMENTS),
        );
        for candidate in found {
            let element = self.element(&candidate, &[]);
            self.selection.picked.push(Picked {
                id: candidate.id,
                viewport,
                rect: candidate.rect,
                element,
            });
        }
    }

    fn element(&self, c: &Candidate, parents: &[Candidate]) -> Element {
        let node = self.nodes.get(&c.id.accesskit_id());
        let label = node.map(node_text).unwrap_or_default();
        let role = match node.map(Node::role) {
            None | Some(Role::Unknown) if c.clickable => "Unnamed clickable element".to_owned(),
            None | Some(Role::Unknown) => "Unnamed element".to_owned(),
            Some(Role::GenericContainer) => "Container".to_owned(),
            Some(role) => format!("{role:?}"),
        };
        let mut contains = Vec::new();
        self.collect_texts(c.id.accesskit_id(), &mut contains);
        contains.retain(|t| *t != label);
        let mut nearby = Vec::new();
        // Containers often nest without adding anything, so go up to the first
        // one that has other text in it.
        for parent in parents {
            self.collect_texts(parent.id.accesskit_id(), &mut nearby);
            nearby.retain(|t| *t != label && !contains.contains(t));
            if !nearby.is_empty() {
                break;
            }
        }
        Element {
            role,
            label,
            widget_id: widget_id(c.id),
            enabled: c.enabled,
            rect: c.rect.into(),
            contains,
            nearby,
            source: self.sources.get(&c.id).cloned().unwrap_or_default(),
        }
    }

    fn collect_texts(&self, id: NodeId, out: &mut Vec<String>) {
        let Some(node) = self.nodes.get(&id) else {
            return;
        };
        for child in node.children() {
            if out.len() >= MAX_TEXTS {
                return;
            }
            if let Some(node) = self.nodes.get(child) {
                let text = node_text(node);
                if !text.is_empty() && !out.contains(&text) {
                    out.push(text);
                }
            }
            self.collect_texts(*child, out);
        }
    }

    fn paint(&self, ctx: &Context, viewport: ViewportId) {
        // Painting on the debug layer creates no widgets, so this is safe in a hook.
        let painter = ctx.debug_painter();
        for (i, picked) in self.selection.picked.iter().enumerate() {
            if picked.viewport == viewport {
                outline(&painter, picked.rect, 2.0);
                tag(&painter, picked.rect, &format!("{}", i + 1));
            }
        }
        if let Some((v, start, _)) = &self.press
            && *v == viewport
            && let Some(pos) = ctx.input(|i| i.pointer.hover_pos())
            && start.distance(pos) > DRAG_THRESHOLD
        {
            outline(&painter, Rect::from_two_pos(*start, pos), 1.0);
            return;
        }
        if self.hovered_viewport != viewport {
            return;
        }
        if let Some(c) = self.candidates.get(self.level) {
            outline(&painter, c.rect, 1.5);
            let element = self.element(c, &[]);
            let text = match element.main_source() {
                Some(s) => format!("{}   {}:{}", element.title(), s.file, s.line),
                None => element.title(),
            };
            tag(&painter, c.rect, &text);
            ctx.set_cursor_icon(CursorIcon::Crosshair);
        }
    }
}

/// The tool's egui hooks. They only observe and paint: egui locks a plugin
/// while its hook runs, so creating a widget in here would deadlock.
pub(crate) struct Hooks(pub Arc<Mutex<Picker>>);

impl egui::Plugin for Hooks {
    fn debug_name(&self) -> &'static str {
        "egui-clicket"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut egui::RawInput) {
        lock(&self.0).on_input(ctx, input);
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        lock(&self.0).on_end_pass(ui.ctx());
    }

    fn output_hook(&mut self, _ctx: &Context, output: &mut egui::FullOutput) {
        let picker = &mut *lock(&self.0);
        let update = output.platform_output.accesskit_update.as_ref();
        if picker.mode == Mode::Picking {
            if let Some(update) = update {
                picker.nodes.extend(update.nodes.iter().cloned());
            }
        } else if picker.we_enabled_accesskit {
            // The tree may still arrive once after we switched it off.
            if update.is_none() || picker.accesskit_was_on {
                picker.we_enabled_accesskit = false;
            }
        } else {
            picker.accesskit_was_on = update.is_some();
        }
    }

    #[cfg(debug_assertions)]
    fn on_widget_under_pointer(&mut self, _ctx: &Context, widget: &WidgetRect) {
        let picker = &mut *lock(&self.0);
        if picker.mode == Mode::Picking && !picker.sources.contains_key(&widget.id) {
            let source = picker.filter.capture();
            picker.sources.insert(widget.id, source);
        }
    }
}

pub(crate) fn widget_id(id: Id) -> String {
    format!("{:016x}", id.value())
}

fn node_text(node: &Node) -> String {
    let text = node.label().or(node.value()).unwrap_or_default();
    // Icon fonts live in the private use area and mean nothing as text.
    let text: String = text
        .chars()
        .filter(|c| !('\u{e000}'..='\u{f8ff}').contains(c))
        .collect();
    shorten(&text.split_whitespace().collect::<Vec<_>>().join(" "), 200)
}

fn outline(painter: &egui::Painter, rect: Rect, width: f32) {
    painter.rect(
        rect,
        2.0,
        ACCENT.gamma_multiply(0.12),
        Stroke::new(width, ACCENT),
        StrokeKind::Outside,
    );
}

/// A small label above the rectangle, or below it at the top of the window.
fn tag(painter: &egui::Painter, rect: Rect, text: &str) {
    let galley = painter.layout_no_wrap(
        text.to_owned(),
        egui::FontId::proportional(12.0),
        Color32::WHITE,
    );
    let size = galley.size() + egui::vec2(10.0, 4.0);
    let window = painter.ctx().viewport_rect();
    let y = if rect.top() - size.y - 2.0 >= window.top() {
        rect.top() - size.y - 2.0
    } else {
        (rect.bottom() + 2.0).min(window.bottom() - size.y)
    };
    let x = rect.left().min(window.right() - size.x).max(window.left());
    let background = Rect::from_min_size(egui::pos2(x, y), size);
    painter.rect_filled(background, 3.0, ACCENT.gamma_multiply(0.95).to_opaque());
    painter.galley(
        background.min + egui::vec2(5.0, 2.0),
        galley,
        Color32::WHITE,
    );
}

fn repaint_all(ctx: &Context) {
    let viewports: Vec<ViewportId> =
        ctx.input(|i| i.raw.viewports.keys().copied().collect::<Vec<_>>());
    ctx.request_repaint_of(ViewportId::ROOT);
    for viewport in viewports {
        ctx.request_repaint_of(viewport);
    }
}
