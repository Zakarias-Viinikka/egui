use eframe::egui;
use egui::text::{LayoutJob, TextWrapping};
use std::path::PathBuf;
use std::sync::Arc;

use app_core::chain::{popup, report, writer, Chain, ChainOutcome, StepStatus, Verb};
use app_core::terminal_router::surface_review::SurfaceReview;
use every_page_ever::ReusableComponents::close_button::ui as close_button;
use every_page_ever::ReusableComponents::diff_viewer::syntax;
use every_page_ever::ReusableComponents::diff_viewer::ui as diff_viewer;
use every_page_ever::ReusableComponents::glass_button::ui::{
    self as glass_button, BlockState, Icon as GlassIcon,
};

const ERROR_COLOR: egui::Color32 = egui::Color32::from_rgb(210, 80, 80);
const CAPTION_COLOR: egui::Color32 = egui::Color32::from_rgb(220, 220, 220);
const CAPTION_MARKED_COLOR: egui::Color32 = egui::Color32::from_rgb(230, 180, 90);
const BOUNDARY_GREEN: egui::Color32 = egui::Color32::from_rgb(100, 200, 120);
const BOUNDARY_AMBER: egui::Color32 = egui::Color32::from_rgb(230, 180, 90);
const BOUNDARY_ORANGE: egui::Color32 = egui::Color32::from_rgb(240, 110, 40);
const CHIP_PAD_X: f32 = 8.0;
const CHIP_PAD_Y: f32 = 3.0;
const CLOSE_TIP: &str = "Hide this window. The waiting chain stays waiting.";
const PILL_TIP: &str = "Switch between the changed lines and the whole file.";
const SURFACE_BANNER_BG: egui::Color32 = egui::Color32::from_rgb(60, 42, 12);
const SURFACE_BANNER_BORDER: egui::Color32 = egui::Color32::from_rgb(230, 160, 40);
const SURFACE_BANNER_TEXT: egui::Color32 = egui::Color32::from_rgb(255, 200, 110);
const CAPTION_MIN_H: f32 = 28.0;
/// Height given to the review window's note field.
const NOTE_H: f32 = 22.0;
/// Narrowest the note field may get before it is left out rather than drawn
/// as a sliver.
const NOTE_MIN_W: f32 = 160.0;
/// Width of the wide Allow button, and of the slot the plain Confirm sits in.
const APPROVE_W: f32 = 168.0;
const NOTE_HINT: &str = "optional note: goes to the model with the report";
const NOTE_BG: egui::Color32 = egui::Color32::from_rgb(18, 19, 23);
const NOTE_TEXT: egui::Color32 = egui::Color32::from_rgb(225, 225, 225);
const PILL_RESERVE: f32 = 146.0;
const PEN_TIP: &str = "edit this step's target";

use app_core::terminal_router::surface_review::BannerKind;

fn banner_title(kind: BannerKind) -> &'static str {
    match kind {
        BannerKind::CargoRun => "RUN REQUEST",
        BannerKind::Execute => "EXECUTE REQUEST",
        BannerKind::Delete => "DELETE REQUEST",
        BannerKind::Rename => "RENAME REQUEST",
        BannerKind::Move => "MOVE REQUEST",
        BannerKind::Exec => "CHMOD REQUEST",
    }
}

fn banner_colors(kind: BannerKind) -> (egui::Color32, egui::Color32, egui::Color32) {
    match kind {
        BannerKind::CargoRun => (SURFACE_BANNER_BG, SURFACE_BANNER_BORDER, SURFACE_BANNER_TEXT),
        BannerKind::Execute => (
            egui::Color32::from_rgb(48, 20, 56),
            egui::Color32::from_rgb(200, 90, 220),
            egui::Color32::from_rgb(230, 170, 240),
        ),
        BannerKind::Delete => (
            egui::Color32::from_rgb(60, 16, 16),
            egui::Color32::from_rgb(220, 70, 70),
            egui::Color32::from_rgb(255, 180, 180),
        ),
        BannerKind::Rename => (
            egui::Color32::from_rgb(14, 48, 48),
            egui::Color32::from_rgb(70, 190, 190),
            egui::Color32::from_rgb(180, 240, 240),
        ),
        BannerKind::Move => (
            egui::Color32::from_rgb(14, 48, 48),
            egui::Color32::from_rgb(70, 190, 190),
            egui::Color32::from_rgb(180, 240, 240),
        ),
        BannerKind::Exec => (
            egui::Color32::from_rgb(60, 30, 12),
            egui::Color32::from_rgb(240, 110, 40),
            egui::Color32::from_rgb(255, 200, 140),
        ),
    }
}

fn banner_hint(kind: BannerKind) -> &'static str {
    match kind {
        BannerKind::CargoRun => "confirm = run it, deny = don't",
        BannerKind::Execute => "confirm = run it, deny = don't",
        BannerKind::Delete => "confirm = delete it, deny = don't",
        BannerKind::Rename => "confirm = rename it, deny = don't",
        BannerKind::Move => "confirm = move it, deny = don't",
        BannerKind::Exec => "confirm = make it executable, deny = don't",
    }
}

fn step_folder(chain: Option<&Arc<Chain>>, i: usize) -> Option<PathBuf> {
    chain
        .and_then(|c| c.steps.get(i))
        .and_then(|s| s.path.parent().map(|p| p.to_path_buf()))
}

/// Visible step numbers reordered so steps that touch the same folder sit
/// together. Within a folder the original step order is kept. A step's
/// folder is the parent of its target path; a move or rename groups by its
/// source folder.
fn blocks_ordered_by_folder(chain: Option<&Arc<Chain>>, visible: &[usize]) -> Vec<usize> {
    let mut ordered = visible.to_vec();
    ordered.sort_by(|&a, &b| {
        step_folder(chain, a)
            .cmp(&step_folder(chain, b))
            .then(a.cmp(&b))
    });
    ordered
}

/// "md files only", "txt files only" or "md/txt files only" when every step
/// in the chain targets one of those extensions. None otherwise.
fn file_type_note(chain: &Chain) -> Option<&'static str> {
    let mut has_md = false;
    let mut has_txt = false;
    for s in &chain.steps {
        match s.path.extension().and_then(|e| e.to_str()) {
            Some("md") => has_md = true,
            Some("txt") => has_txt = true,
            _ => return None,
        }
    }
    match (has_md, has_txt) {
        (true, true) => Some("md/txt files only"),
        (true, false) => Some("md files only"),
        (false, true) => Some("txt files only"),
        (false, false) => None,
    }
}

fn boundary_chip_text(boundary: &std::path::Path, chain: &Chain) -> String {
    let base = if boundary == std::path::Path::new("/") {
        "edits span the whole disk".to_string()
    } else {
        format!("confined to {}/", boundary.display())
    };
    match file_type_note(chain) {
        Some(note) => format!("{base} \u{00b7} {note}"),
        None => base,
    }
}

fn boundary_chip_color(boundary: &std::path::Path) -> egui::Color32 {
    if boundary == std::path::Path::new("/") {
        return BOUNDARY_ORANGE;
    }
    let normal = boundary
        .components()
        .filter(|c| matches!(c, std::path::Component::Normal(_)))
        .count();
    if normal <= 2 {
        BOUNDARY_AMBER
    } else {
        BOUNDARY_GREEN
    }
}

fn chip_galley(
    ui: &egui::Ui,
    text: &str,
    color: egui::Color32,
    max_w: f32,
) -> Arc<egui::Galley> {
    let font = egui::FontId::monospace(11.0);
    let avail = (max_w - CHIP_PAD_X * 2.0).max(24.0);
    let full = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), color);
    if full.size().x <= avail {
        return full;
    }
    let chars: Vec<char> = text.chars().collect();
    for k in 1..chars.len() {
        let candidate: String = std::iter::once('\u{2026}')
            .chain(chars[k..].iter().copied())
            .collect();
        let g = ui
            .painter()
            .layout_no_wrap(candidate, font.clone(), color);
        if g.size().x <= avail {
            return g;
        }
    }
    ui.painter()
        .layout_no_wrap("\u{2026}".to_string(), font, color)
}

fn verb_word(v: Verb) -> &'static str {
    match v {
        Verb::Create => "create",
        Verb::Replace => "replace",
        Verb::Overwrite => "overwrite",
        Verb::Append => "append",
        Verb::Remove => "delete",
        Verb::RemoveDir => "rmdir",
        Verb::Cargo => "cargo",
        Verb::Run => "run",
        Verb::Move => "move",
        Verb::Mkdir => "mkdir",
        Verb::Chmod => "chmod",
        Verb::Rename => "rename",
        Verb::AstGrep => "astgrep",
    }
}

fn verb_accent(v: Verb) -> egui::Color32 {
    match v {
        Verb::Create | Verb::Mkdir => egui::Color32::from_rgb(100, 200, 120),
        Verb::Replace | Verb::Overwrite | Verb::Append => egui::Color32::from_rgb(100, 160, 220),
        Verb::Remove | Verb::RemoveDir => egui::Color32::from_rgb(210, 80, 80),
        Verb::Move | Verb::Rename | Verb::AstGrep => egui::Color32::from_rgb(90, 200, 220),
        Verb::Cargo => egui::Color32::from_rgb(230, 160, 40),
        Verb::Run => egui::Color32::from_rgb(200, 90, 220),
        Verb::Chmod => egui::Color32::from_rgb(240, 110, 40),
    }
}

/// Two-letter label drawn inside a step block, in the step's accent color.
fn verb_glyph(v: Verb) -> &'static str {
    match v {
        Verb::Create => "cr",
        Verb::Replace | Verb::Overwrite | Verb::Append => "ed",
        Verb::Remove => "dl",
        Verb::Move => "mv",
        Verb::Mkdir => "mk",
        Verb::RemoveDir => "rd",
        Verb::Cargo => "cg",
        Verb::Run => "rn",
        Verb::Chmod => "cx",
        Verb::Rename => "nm",
        Verb::AstGrep => "ag",
    }
}

/// A merged delete-then-create pair reads like an edit. Otherwise
/// accent/glyph/word come from the step's own verb.
fn block_accent(chain: Option<&Arc<Chain>>, idx: usize) -> Option<egui::Color32> {
    let c = chain?;
    let step = c.steps.get(idx)?;
    if c.merged_partner(idx).is_some() {
        Some(egui::Color32::from_rgb(100, 160, 220))
    } else {
        Some(verb_accent(step.step.verb))
    }
}

fn block_glyph(chain: Option<&Arc<Chain>>, idx: usize) -> &'static str {
    let Some(c) = chain else { return "" };
    let Some(step) = c.steps.get(idx) else { return "" };
    if c.merged_partner(idx).is_some() {
        "ed"
    } else {
        verb_glyph(step.step.verb)
    }
}

fn block_word(chain: Option<&Arc<Chain>>, idx: usize) -> &'static str {
    let Some(c) = chain else { return "step" };
    if c.merged_partner(idx).is_some() {
        "delete then create"
    } else {
        c.steps.get(idx).map(|s| verb_word(s.step.verb)).unwrap_or("step")
    }
}

fn draw_banner(ui: &egui::Ui, rect: egui::Rect, kind: BannerKind) {
    let (bg, border, text) = banner_colors(kind);
    ui.painter().rect(
        rect,
        8.0,
        bg,
        egui::Stroke::new(2.0, border),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 16.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        banner_title(kind),
        egui::FontId::proportional(22.0),
        text,
    );
    ui.painter().text(
        egui::pos2(rect.right() - 16.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        banner_hint(kind),
        egui::FontId::proportional(14.0),
        text,
    );
}

/// Rects shared by the chain page and the surface review page. Built once
/// per frame so the caption can grow when a path wraps.
struct PageLayout {
    banner: Option<egui::Rect>,
    caption: egui::Rect,
    viewer: egui::Rect,
    /// Where the review window's note field goes. Zero-size rect when the
    /// page has no note field, or no room for one.
    note: egui::Rect,
    button_y: f32,
    button_size: f32,
    block_size: f32,
    block_col_x: f32,
    gap: f32,
    close_center: egui::Pos2,
    error_rect: egui::Rect,
    pill_center: egui::Pos2,
}

impl PageLayout {
    fn new(
        screen: egui::Rect,
        has_banner: bool,
        has_blocks: bool,
        caption_h: f32,
        note_h: f32,
    ) -> Self {
        let margin = 40.0;
        let banner_h = 52.0;
        let buttons_h = 64.0;
        let blocks_col_w: f32 = 56.0;
        let gap = 12.0;
        let button_size = 44.0;
        let block_size = 32.0;

        let right_pad = if has_blocks { blocks_col_w + gap } else { 0.0 };
        let banner_offset = if has_banner { banner_h + gap } else { 0.0 };

        let banner = if has_banner {
            Some(egui::Rect::from_min_max(
                egui::pos2(screen.left() + margin, screen.top() + margin),
                egui::pos2(screen.right() - margin, screen.top() + margin + banner_h),
            ))
        } else {
            None
        };

        let caption_top = screen.top() + margin + banner_offset;
        let caption = egui::Rect::from_min_max(
            egui::pos2(screen.left() + margin, caption_top),
            egui::pos2(screen.right() - margin - right_pad, caption_top + caption_h),
        );

        // The note field shares the button row, to the left of the buttons,
        // so it takes no height away from the diff. The buttons are centered
        // on the viewer, so the row's left edge is what the field has to
        // stop at.
        let viewer = egui::Rect::from_min_max(
            egui::pos2(screen.left() + margin, caption_top + caption_h + gap),
            egui::pos2(
                screen.right() - margin - right_pad,
                screen.bottom() - margin - buttons_h,
            ),
        );

        let block_col_x = viewer.right() + gap + blocks_col_w / 2.0;
        let button_y = screen.bottom() - margin - buttons_h / 2.0;
        let row_left =
            viewer.center().x - (3.0 * button_size + 2.0 * gap + APPROVE_W) / 2.0;
        let note_w = (row_left - 2.0 * gap - viewer.left()).max(0.0);
        let note = if note_h > 0.0 && note_w >= NOTE_MIN_W {
            egui::Rect::from_min_max(
                egui::pos2(viewer.left(), button_y - note_h / 2.0),
                egui::pos2(viewer.left() + note_w, button_y + note_h / 2.0),
            )
        } else {
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::ZERO)
        };
        let close_center = egui::pos2(screen.right() - 20.0, screen.top() + 20.0);
        let error_rect = egui::Rect::from_min_max(
            egui::pos2(screen.left() + margin, screen.bottom() - 46.0),
            egui::pos2(screen.right() - margin, screen.bottom() - 16.0),
        );
        let pill_center = egui::pos2(caption.right() - 50.0, caption.center().y);

        Self {
            banner,
            caption,
            viewer,
            note,
            button_y,
            button_size,
            block_size,
            block_col_x,
            gap,
            close_center,
            error_rect,
            pill_center,
        }
    }
}

fn caption_wrap_width(screen: egui::Rect, has_blocks: bool) -> f32 {
    let margin = 40.0;
    let blocks_col_w = 56.0;
    let gap = 12.0;
    let right_pad = if has_blocks { blocks_col_w + gap } else { 0.0 };
    ((screen.right() - margin - right_pad) - (screen.left() + margin) - PILL_RESERVE).max(120.0)
}

fn caption_area(screen: egui::Rect, has_blocks: bool) -> (f32, f32) {
    let margin = 40.0;
    let blocks_col_w = 56.0;
    let gap = 12.0;
    let right_pad = if has_blocks { blocks_col_w + gap } else { 0.0 };
    (screen.left() + margin, screen.right() - margin - right_pad)
}

fn pill_width(ui: &egui::Ui, label: &str) -> f32 {
    let font = egui::FontId::monospace(12.0);
    let text_w = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, egui::Color32::WHITE)
        .size()
        .x;
    text_w + 20.0
}

fn layout_caption(
    ui: &egui::Ui,
    text: &str,
    color: egui::Color32,
    wrap_width: f32,
) -> Arc<egui::Galley> {
    let mut job = LayoutJob::single_section(
        text.to_string(),
        egui::TextFormat {
            font_id: egui::FontId::monospace(13.0),
            color,
            ..Default::default()
        },
    );
    job.wrap = TextWrapping {
        max_width: wrap_width,
        ..Default::default()
    };
    ui.fonts_mut(|f| f.layout_job(job))
}


pub struct NecessaryStructForEgui {
    shown: Option<Arc<Chain>>,
    error_line: Option<String>,
    shown_step: usize,
    marked: Vec<bool>,
    visited: Vec<bool>,
    verified: Vec<bool>,
    allowed: Vec<bool>,
    shown_surface: Option<Arc<SurfaceReview>>,
    surface_step: usize,
    menu_open: bool,
    prev_menu_open: bool,
    menu_folders: Vec<PathBuf>,
    menu_draft: String,
    menu_error: Option<String>,
    menu_hidden: Vec<String>,
    menu_hidden_draft: String,
    menu_hidden_error: Option<String>,
    menu_extensions: Vec<String>,
    menu_extensions_draft: String,
    menu_extensions_error: Option<String>,
    menu_protected: Vec<String>,
    menu_protected_draft: String,
    menu_protected_error: Option<String>,
    /// When true, the viewer shows every line of the step instead of the
    /// snippet around the change.
    full_file: bool,
    /// Set for one frame when the pill is clicked, so the viewer scrolls
    /// to the first change after switching modes.
    scroll_to_change_pending: bool,
    did_init_style: bool,
    /// Loaded lazily the first time a step needs syntax colors.
    engine: Option<syntax::SyntaxEngine>,
    /// Syntax tables per chain step, built when the step is first shown.
    step_tables: Vec<Option<syntax::PairTables>>,
    /// Syntax tables per surface review file.
    surface_tables: Vec<Option<syntax::PairTables>>,
    /// Full-file rows per chain step, built on first toggle.
    step_full: Vec<Option<Vec<app_core::text_diff::DiffRowProcessedForUi>>>,
    /// Full-file rows per surface review file, built on first toggle.
    surface_full: Vec<Option<Vec<app_core::text_diff::DiffRowProcessedForUi>>>,
    /// True when a hidden step failed at confirm and every step must be
    /// shown so the user can see it. Reset on new chain.
    revealed_all: bool,
    /// Open edit-title field: (step index, draft). None means the pen is
    /// not in use.
    title_edit: Option<(usize, String)>,
    /// Set when a new chain arrives; cleared after the first chain-review
    /// frame draws. Prevents a stray Enter from approving anything on
    /// the very first frame.
    skip_enter_once: bool,
    /// Set when an arrow key moves the selection. The blocks column
    /// scrolls the shown block into view that frame, then clears it.
    scroll_block_into_view: bool,
    /// Text in the review window's note field. Mirrored onto the chain's
    /// reviewer note whenever it changes, so it's in the report the
    /// moment Confirm or Deny is pressed.
    note_draft: String,
    /// True while the note field has the caret, so arrow keys move the
    /// caret rather than the step selection.
    note_has_focus: bool,
}

impl Default for NecessaryStructForEgui {
    fn default() -> Self {
        Self {
            shown: None,
            error_line: None,
            shown_step: 0,
            marked: Vec::new(),
            visited: Vec::new(),
            verified: Vec::new(),
            allowed: Vec::new(),
            shown_surface: None,
            surface_step: 0,
            menu_open: false,
            prev_menu_open: false,
            menu_folders: Vec::new(),
            menu_draft: String::new(),
            menu_error: None,
            menu_hidden: Vec::new(),
            menu_hidden_draft: String::new(),
            menu_hidden_error: None,
            menu_extensions: Vec::new(),
            menu_extensions_draft: String::new(),
            menu_extensions_error: None,
            menu_protected: Vec::new(),
            menu_protected_draft: String::new(),
            menu_protected_error: None,
            full_file: false,
            scroll_to_change_pending: false,
            did_init_style: false,
            engine: None,
            step_tables: Vec::new(),
            surface_tables: Vec::new(),
            step_full: Vec::new(),
            surface_full: Vec::new(),
            revealed_all: false,
            title_edit: None,
            skip_enter_once: false,
            scroll_block_into_view: false,
            note_draft: String::new(),
            note_has_focus: false,
        }
    }
}

impl NecessaryStructForEgui {
    pub fn open_menu(&mut self) {
        self.menu_open = true;
        self.menu_folders = app_core::chain::whitelist::load();
        self.menu_draft.clear();
        self.menu_error = None;
        self.menu_hidden = app_core::chain::whitelist::load_hidden();
        self.menu_hidden_draft.clear();
        self.menu_hidden_error = None;
        self.menu_extensions = app_core::chain::whitelist::load_extensions();
        self.menu_extensions_draft.clear();
        self.menu_extensions_error = None;
        self.menu_protected = app_core::chain::protected::load_lines();
        self.menu_protected_draft.clear();
        self.menu_protected_error = None;
    }
}

impl eframe::App for NecessaryStructForEgui {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.8]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.did_init_style {
            self.did_init_style = true;
            ui.ctx()
                .all_styles_mut(|style| style.interaction.tooltip_delay = 0.15);
        }

        if app_core::terminal_router::take_menu_request() {
            self.open_menu();
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Visible(true));
            app_core::terminal_router::route_requests::focus_window();
        }

        if app_core::terminal_router::take_show_request() {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Visible(true));
            app_core::terminal_router::route_requests::focus_window();
        }

        let current_surface = app_core::terminal_router::current_surface_review();
        let surface_changed = match (&self.shown_surface, &current_surface) {
            (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
            (None, None) => false,
            _ => true,
        };
        if surface_changed {
            let was_shown = self.shown_surface.is_some();
            let now_none = current_surface.is_none();
            self.shown_surface = current_surface;
            self.surface_step = 0;
            self.full_file = false;
            self.surface_tables.clear();
            self.surface_full.clear();
            if was_shown && now_none {
                // The review was withdrawn by its own handler (cancel,
                // timeout) without the UI having cleared it. Hide.
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
            if self.shown_surface.is_some() {
                self.menu_open = false;
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Visible(true));
                app_core::terminal_router::route_requests::focus_window();
            }
        }

        let current = app_core::terminal_router::current_pending();
        let changed = match (&self.shown, &current) {
            (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
            (None, None) => false,
            _ => true,
        };
        if changed {
            // If the slot went from Some to None without the UI having
            // cleared it, the chain-run handler withdrew it. Hide.
            let was_shown = self.shown.is_some();
            let now_none = current.is_none();
            self.shown = current;
            if was_shown && now_none {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
            self.error_line = None;
            self.shown_step = 0;
            self.full_file = false;
            self.step_tables.clear();
            self.step_full.clear();
            self.marked = self
                .shown
                .as_ref()
                .map(|c| vec![false; c.steps.len()])
                .unwrap_or_default();
            self.visited = self
                .shown
                .as_ref()
                .map(|c| vec![false; c.steps.len()])
                .unwrap_or_default();
            self.verified = self
                .shown
                .as_ref()
                .map(|c| vec![false; c.steps.len()])
                .unwrap_or_default();
            self.allowed = self
                .shown
                .as_ref()
                .map(|c| vec![false; c.steps.len()])
                .unwrap_or_default();
            self.revealed_all = false;
            self.title_edit = None;
            self.skip_enter_once = true;
            self.note_draft.clear();
            self.note_has_focus = false;
            if let Some(c) = self.shown.clone() {
                // Select the first block in the column. The column is
                // grouped by folder, so that is not always the lowest step
                // number, and a partial review can hide step 0 entirely.
                let visible = visible_steps(&c, false);
                let ordered = blocks_ordered_by_folder(Some(&c), &visible);
                self.shown_step = ordered.first().copied().unwrap_or(0);
                self.scroll_block_into_view = true;
            }
            app_core::log::note(
                "ui",
                &format!("pending changed: shown={}", self.shown.is_some()),
            );
            if self.shown.is_some() {
                self.menu_open = false;
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Visible(true));
                app_core::terminal_router::route_requests::focus_window();
                app_core::log::note("ui", "asked for visible + focus");
            }
        }

        if self.menu_open != self.prev_menu_open {
            let cmd = if self.menu_open {
                egui::ViewportCommand::Visible(true)
            } else {
                egui::ViewportCommand::Visible(false)
            };
            ui.ctx().send_viewport_cmd(cmd);
            self.prev_menu_open = self.menu_open;
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(egui::Color32::TRANSPARENT))
            .show(ui, |ui| {
                let ctx = CtxForActuallyDrawing { ui };
                self.literally_draw_the_page(ctx);
            });
    }
}

pub trait LiterallyDrawThePage {
    fn literally_draw_the_page(&mut self, ctx: CtxForActuallyDrawing);
}

impl LiterallyDrawThePage for NecessaryStructForEgui {
    fn literally_draw_the_page(&mut self, ctx: CtxForActuallyDrawing) {
        let ui = ctx.ui;
        let screen = ui.available_rect_before_wrap();
        let title_edit_was_open = self.title_edit.is_some();

        if self.shown_surface.is_some() {
            self.draw_surface_review(ui, screen);
            return;
        }
        if self.shown.is_none() && self.menu_open {
            self.draw_menu(ui, screen);
            return;
        }

        let chain = self.shown.clone();
        let step_count = chain.as_ref().map(|c| c.steps.len()).unwrap_or(0);
        let visible = chain
            .as_ref()
            .map(|c| visible_steps(c, self.revealed_all))
            .unwrap_or_default();
        let visible_count = visible.len();
        let show_blocks = visible_count > 1;
        let ordered = blocks_ordered_by_folder(chain.as_ref(), &visible);

        if !title_edit_was_open && !self.note_has_focus {
            let up = ui.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)
            });
            let down = ui.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)
            });
            if up || down {
                let next = step_after_arrow(&ordered, self.shown_step, up);
                if next != self.shown_step {
                    self.shown_step = next;
                    self.scroll_block_into_view = true;
                }
            }
        }

        let banner_kind = chain
            .as_ref()
            .and_then(|c| {
                let display_idx = c.display_index(self.shown_step);
                let step = c.steps.get(display_idx)?;
                if c.merged_partner(display_idx).is_some() {
                    return None;
                }
                match step.step.verb {
                    Verb::Remove => Some(BannerKind::Delete),
                    Verb::RemoveDir => Some(BannerKind::Delete),
                    Verb::Move => Some(BannerKind::Move),
                    Verb::Rename | Verb::AstGrep => Some(BannerKind::Rename),
                    Verb::Cargo => Some(BannerKind::CargoRun),
                    Verb::Run => Some(BannerKind::Execute),
                    Verb::Chmod => Some(BannerKind::Exec),
                    _ => None,
                }
            });
        let has_banner = banner_kind.is_some();

        let pill_label = if self.full_file {
            "changes only"
        } else {
            "full file"
        };
        let (cap_left, cap_right) = caption_area(screen, show_blocks);
        let cap_area_w = cap_right - cap_left;
        let pill_w = pill_width(ui, pill_label);
        let pill_left = cap_right - 50.0 - pill_w / 2.0;
        let pen_center_x = pill_left - 6.0 - 11.0;
        let chip_right = pen_center_x - 11.0 - 8.0;
        let chip_max_w = cap_area_w * 0.45;
        let chip = chain.as_ref().map(|c| {
            let text = boundary_chip_text(&c.boundary, c);
            let color = boundary_chip_color(&c.boundary);
            let g = chip_galley(ui, &text, color, chip_max_w);
            (g, color)
        });
        let chip_w = chip
            .as_ref()
            .map(|(g, _)| g.size().x + CHIP_PAD_X * 2.0)
            .unwrap_or(0.0);
        let wrap_width = if chip.is_some() {
            (chip_right - chip_w - 12.0 - cap_left).max(120.0)
        } else {
            caption_wrap_width(screen, show_blocks)
        };

        let (caption_galley, caption_color) = if let Some(c) = chain.as_ref() {
            let display_idx = c.display_index(self.shown_step);
            if let Some(step) = c.steps.get(display_idx) {
                let merged_partner = c.merged_partner(display_idx);
                let marked = self.marked.get(display_idx).copied().unwrap_or(false);
                let verified = self.verified.get(display_idx).copied().unwrap_or(false);
                let verb = if merged_partner.is_some() {
                    "delete then create".to_string()
                } else {
                    match step.step.verb {
                        Verb::Create => "create".to_string(),
                        Verb::Replace => "replace".to_string(),
                        Verb::Overwrite => "overwrite".to_string(),
                        Verb::Append => "append".to_string(),
                        Verb::Remove => "delete".to_string(),
                        Verb::RemoveDir => "rmdir".to_string(),
                        Verb::Cargo => "cargo".to_string(),
                        Verb::Run => "run".to_string(),
                        Verb::Move | Verb::Rename => {
                            let dest = step
                                .dest
                                .as_ref()
                                .map(|d| d.display().to_string())
                                .unwrap_or_default();
                            let base = format!("\u{2192} {dest}");
                            match app_core::run_trust::trust_note(&step.path) {
                                Some(note) => format!("{base} \u{00b7} {note}"),
                                None => base,
                            }
                        }
                        Verb::Mkdir => "mkdir".to_string(),
                        Verb::Chmod => format!("chmod +x {}", step.path.display()),
                        Verb::AstGrep => format!(
                            "rename identifier {} -> {} in",
                            step.step.old_text, step.step.new_text
                        ),
                    }
                };
                let n_label = if let Some(partner) = merged_partner {
                    format!("steps {} and {}", display_idx + 1, partner + 1)
                } else {
                    format!("step {}", display_idx + 1)
                };
                let m = step_count;
                let suffix = if marked {
                    " \u{00b7} marked for retry"
                } else if verified {
                    " \u{00b7} verified"
                } else {
                    ""
                };
                let override_note = if c
                    .overrides
                    .iter()
                    .any(|o| o.step == display_idx)
                {
                    " \u{00b7} target edited"
                } else {
                    ""
                };
                let effective_count = step_count - c.merges.len();
                let hidden_note = if visible_count < effective_count {
                    format!(
                        " \u{00b7} {} more step(s) in whitelisted folders are written with this one",
                        effective_count - visible_count
                    )
                } else {
                    String::new()
                };
                let astgrep_tail = if merged_partner.is_none() && step.step.verb == Verb::AstGrep {
                    let occurrences: usize = step.files.iter().map(|f| f.occurrences).sum();
                    format!(
                        " \u{00b7} {occurrences} occurrences in {} files",
                        step.files.len()
                    )
                } else {
                    String::new()
                };
                let text = format!(
                    "{n_label} of {m} \u{00b7} {verb} {}{astgrep_tail}{suffix}{override_note}{hidden_note}",
                    step.path.display()
                );
                let color = if marked {
                    CAPTION_MARKED_COLOR
                } else {
                    CAPTION_COLOR
                };
                let g = layout_caption(ui, &text, color, wrap_width);
                (Some(g), color)
            } else {
                (None, CAPTION_COLOR)
            }
        } else {
            (None, CAPTION_COLOR)
        };

        let measured_caption_h = caption_galley
            .as_ref()
            .map(|g| g.size().y)
            .unwrap_or(CAPTION_MIN_H)
            .max(CAPTION_MIN_H);

        let layout = PageLayout::new(
            screen,
            has_banner,
            show_blocks,
            measured_caption_h,
            NOTE_H,
        );

        if let (Some(kind), Some(banner_rect)) = (banner_kind, layout.banner) {
            draw_banner(ui, banner_rect, kind);
        }

        let caption_accent = chain
            .as_ref()
            .and_then(|c| {
                let display_idx = c.display_index(self.shown_step);
                let step = c.steps.get(display_idx)?;
                if c.merged_partner(display_idx).is_some() {
                    Some(egui::Color32::from_rgb(100, 160, 220))
                } else {
                    Some(verb_accent(step.step.verb))
                }
            });

        if let Some(accent) = caption_accent {
            let bar = egui::Rect::from_min_size(
                egui::pos2(layout.caption.left() - 8.0, layout.caption.top() + 4.0),
                egui::vec2(3.0, (measured_caption_h - 8.0).max(4.0)),
            );
            ui.painter().rect_filled(bar, 1.0, accent);
        }

        if let Some(g) = caption_galley {
            ui.painter()
                .galley(layout.caption.left_top(), g, caption_color);
        }

        if let Some((g, color)) = chip {
            let size = g.size() + egui::vec2(CHIP_PAD_X * 2.0, CHIP_PAD_Y * 2.0);
            let rect = egui::Rect::from_min_size(
                egui::pos2(
                    chip_right - size.x,
                    layout.caption.center().y - size.y / 2.0,
                ),
                size,
            );
            ui.painter().rect(
                rect,
                size.y / 2.0,
                egui::Color32::TRANSPARENT,
                egui::Stroke::new(1.0, color),
                egui::StrokeKind::Inside,
            );
            ui.painter()
                .galley(rect.min + egui::vec2(CHIP_PAD_X, CHIP_PAD_Y), g, color);
        }

        if let Some(c) = chain.as_ref() {
            let copy_rect = egui::Rect::from_min_max(
                layout.caption.left_top(),
                egui::pos2(layout.caption.center().x, layout.caption.bottom()),
            );
            let caption_resp = ui.interact(
                copy_rect,
                egui::Id::new("caption_copy_path"),
                egui::Sense::hover(),
            );
            if caption_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                if ui.input(|i| i.pointer.secondary_clicked()) {
                    let display_idx = c.display_index(self.shown_step);
                    if let Some(step) = c.steps.get(display_idx) {
                        popup::notify_copied("Path", &step.path.display().to_string());
                    }
                }
            }
            caption_resp.on_hover_text("Right-click to copy path");
        }
        if chain.is_some() {
            if glass_button::pill_ui(
                ui,
                layout.pill_center,
                "full_file_toggle",
                pill_label,
                self.full_file,
                PILL_TIP,
            ) {
                self.full_file = !self.full_file;
                self.scroll_to_change_pending = true;
            }
        }

        // Edit-title pen. Only shown when the current step has an editable
        // target. Placed just left of the full-file pill.
        // A chain that holds an astgrep step has no pen: replanning it
        // would run the binary again on files the reviewer has not seen.
        let pen_shown = chain
            .as_ref()
            .map(|c| {
                !c.steps.iter().any(|s| s.step.verb == Verb::AstGrep)
                    && c.steps
                        .get(self.shown_step)
                        .map(|s| s.step.verb.has_editable_target())
                        .unwrap_or(false)
            })
            .unwrap_or(false);
        if pen_shown {
            if glass_button::pen_ui(
                ui,
                egui::pos2(pen_center_x, layout.caption.center().y),
                "edit_title_pen",
                PEN_TIP,
            ) {
                match &self.title_edit {
                    Some((idx, _)) if *idx == self.shown_step => {
                        self.title_edit = None;
                        self.error_line = None;
                    }
                    _ => {
                        if let Some(c) = chain.as_ref() {
                            if let Some(s) = c.steps.get(self.shown_step) {
                                self.title_edit =
                                    Some((self.shown_step, app_core::chain::play::target_draft(s)));
                            }
                        }
                    }
                }
            }
        }

        // Open edit-title field. Drawn over the caption; the layout below
        // is unchanged because the caption was measured without it.
        if let Some((idx, _)) = self.title_edit.clone() {
            if idx != self.shown_step {
                self.title_edit = None;
            } else if let Some((_, mut draft)) = self.title_edit.take() {
                let te_rect = egui::Rect::from_min_max(
                    egui::pos2(layout.caption.left(), layout.caption.top()),
                    egui::pos2(
                        pen_center_x - 11.0 - 6.0,
                        layout.caption.top() + 22.0,
                    ),
                );
                // Consume Enter before the TextEdit sees it, so we
                // commit even though egui's single-line Edit eats the
                // key internally.
                let enter_pressed = ui.input_mut(|i| {
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                });
                let resp = ui.put(
                    te_rect,
                    egui::TextEdit::singleline(&mut draft)
                        .font(egui::TextStyle::Monospace)
                        .desired_width(te_rect.width()),
                );
                if !resp.has_focus() {
                    resp.request_focus();
                }
                let esc = ui.input_mut(|i| {
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
                });
                if enter_pressed {
                    commit_title_edit(self, ui, &chain, idx, &draft);
                } else if esc {
                    self.title_edit = None;
                    self.error_line = None;
                } else if resp.lost_focus() {
                    self.title_edit = None;
                } else {
                    self.title_edit = Some((idx, draft));
                }
            }
        }

        if self.full_file {
            if let Some(c) = chain.as_ref() {
                self.ensure_step_full(c, self.shown_step);
            }
        }
        if let Some(c) = chain.as_ref() {
            self.ensure_step_tables(c, self.shown_step);
        }
        let blocks: &[app_core::text_diff::DiffRowProcessedForUi] = if self.full_file {
            self.step_full
                .get(self.shown_step)
                .and_then(|b| b.as_deref())
                .unwrap_or(&[])
        } else {
            chain
                .as_ref()
                .and_then(|c| c.steps.get(self.shown_step))
                .map(|s| s.rows.as_slice())
                .unwrap_or(&[])
        };

        let move_spans: &[app_core::text_diff::MoveSpan] = chain
            .as_ref()
            .and_then(|c| c.steps.get(self.shown_step))
            .map(|s| s.move_spans.as_slice())
            .unwrap_or(&[]);

        let scroll_once = self.scroll_to_change_pending;
        self.scroll_to_change_pending = false;
        let right_accent = chain
            .as_ref()
            .and_then(|c| c.steps.get(self.shown_step))
            .and_then(|s| match s.step.verb {
                Verb::Run | Verb::Cargo => Some(egui::Color32::from_rgb(200, 90, 220)),
                _ => None,
            });

        let moves_mode = if self.full_file {
            diff_viewer::MoveDisplay::Classic
        } else {
            diff_viewer::MoveDisplay::Dimmed
        };
        let tables = self
            .step_tables
            .get(self.shown_step)
            .and_then(|t| t.as_ref());
        diff_viewer::diff_viewer_ui_no_copy(
            ui,
            layout.viewer,
            blocks,
            diff_viewer::DiffViewerParams {
                move_spans,
                scroll_id: egui::Id::new(("diff_scroll", self.shown_step, self.full_file)),
                scroll_to_change_once: scroll_once,
                right_accent,
                moves: moves_mode,
                left_colors: tables.map(|t| &t.left),
                right_colors: tables.map(|t| &t.right),
            },
        );

        draw_note_field(self, ui, &chain, layout.note);

        let mut clicked_step: Option<usize> = None;
        if show_blocks {
            let col_left = layout.viewer.right() + layout.gap;
            let col_rect = egui::Rect::from_min_max(
                egui::pos2(col_left, layout.viewer.top()),
                egui::pos2(col_left + 56.0, layout.viewer.bottom()),
            );
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(col_rect)
                    .layout(egui::Layout::top_down(egui::Align::LEFT)),
            );
            let block_center_x = layout.block_col_x;
            let mut group_rects: Vec<(Option<PathBuf>, Vec<egui::Rect>)> = Vec::new();
            egui::ScrollArea::vertical()
                .id_salt("chain_block_column")
                .auto_shrink([false, false])
                .show(&mut child, |ui| {
                    ui.add_space(8.0);
                    for &real_i in &ordered {
                        let folder = step_folder(chain.as_ref(), real_i);
                        let changed = group_rects.last().map_or(true, |(f, _)| *f != folder);
                        if changed && !group_rects.is_empty() {
                            ui.add_space(20.0);
                        }
                        let marked = self.marked.get(real_i).copied().unwrap_or(false);
                        let shown = real_i == self.shown_step;
                        let state = match (marked, shown) {
                            (true, true) => BlockState::MarkedSelected,
                            (true, false) => BlockState::Marked,
                            (false, true) => BlockState::Selected,
                            (false, false) => BlockState::Normal,
                        };
                        let accent = block_accent(chain.as_ref(), real_i);
                        let step_ref = chain.as_ref().and_then(|c| c.steps.get(real_i));
                        let word = block_word(chain.as_ref(), real_i);
                        let partner = chain.as_ref().and_then(|c| c.merged_partner(real_i));
                        let label = if let Some(p) = partner {
                            format!("Steps {} and {}", real_i + 1, p + 1)
                        } else {
                            format!("Step {}", real_i + 1)
                        };
                        let mut tip = if let Some(s) = step_ref {
                            let file_name = s
                                .path
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_else(|| s.path.display().to_string());
                            format!("{} of {}: {} {}", label, step_count, word, file_name)
                        } else {
                            format!("{} of {}", label, step_count)
                        };
                        if marked {
                            tip.push_str(", marked");
                        }
                        if self.verified.get(real_i).copied().unwrap_or(false) {
                            tip.push_str(", verified");
                        }
                        let (row_rect, _) = ui.allocate_exact_size(
                            egui::vec2(col_rect.width(), layout.block_size + 12.0),
                            egui::Sense::hover(),
                        );
                        if self.scroll_block_into_view && real_i == self.shown_step {
                            ui.scroll_to_rect(row_rect, None);
                        }
                        if glass_button::glass_step_block_ui(
                            ui,
                            egui::pos2(block_center_x, row_rect.center().y),
                            real_i,
                            state,
                            accent,
                            block_glyph(chain.as_ref(), real_i),
                            &tip,
                        ) {
                            clicked_step = Some(real_i);
                        }
                        let block_rect = egui::Rect::from_center_size(
                            row_rect.center(),
                            egui::vec2(layout.block_size, layout.block_size),
                        );
                        if changed {
                            group_rects.push((folder, vec![block_rect]));
                        } else if let Some((_, rects)) = group_rects.last_mut() {
                            rects.push(block_rect);
                        }
                    }
                    ui.add_space(layout.block_size + 12.0);
                    if group_rects.len() > 1 {
                        for (_, rects) in &group_rects {
                            let mut bounding = rects[0];
                            for r in &rects[1..] {
                                bounding = bounding.union(*r);
                            }
                            ui.painter().rect_stroke(
                                bounding.expand(10.0),
                                6.0,
                                egui::Stroke::new(1.5, egui::Color32::from_rgba_unmultiplied(150, 160, 175, 200)),
                                egui::StrokeKind::Middle,
                            );
                        }
                    }
                });
        }
        if let Some(i) = clicked_step {
            self.shown_step = i;
        }
        if let Some(slot) = self.visited.get_mut(self.shown_step) {
            *slot = true;
        }
        self.scroll_block_into_view = false;

        if close_button::close_button_ui(ui, layout.close_center, CLOSE_TIP) {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        if let Some(line) = &self.error_line {
            ui.put(
                layout.error_rect,
                egui::Label::new(egui::RichText::new(line.as_str()).color(ERROR_COLOR)).wrap(),
            );
        }

        let shown_verb = chain
            .as_ref()
            .and_then(|c| c.steps.get(self.shown_step))
            .map(|s| s.step.verb);
        let shown_is_special = shown_verb.map(|v| v.is_special()).unwrap_or(false);
        let title_edit_open = self.title_edit.is_some();
        let mut confirmed = false;
        let mut allow_clicked = false;
        let mut mark_clicked = false;
        let esc_deny = !title_edit_was_open
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let mut deny_all_clicked = esc_deny;
        let mut verify_clicked = false;
        if chain.is_some() {
            let approve_w: f32 = APPROVE_W;
            let total_w = 3.0 * layout.button_size + 2.0 * layout.gap + approve_w;
            let start_x =
                layout.viewer.center().x - total_w / 2.0 + layout.button_size / 2.0;
            let step_x = layout.button_size + layout.gap;
            if glass_button::glass_button_ui(
                ui,
                egui::pos2(start_x, layout.button_y),
                0,
                GlassIcon::Verify,
                "Tick this once you have read the step. Run and cargo steps cannot be confirmed until verified.",
            ) {
                verify_clicked = true;
            }
            if glass_button::glass_button_ui(
                ui,
                egui::pos2(start_x + step_x, layout.button_y),
                1,
                GlassIcon::Mark,
                "Leave this step out. Confirm skips marked steps and keeps them for retry.",
            ) {
                mark_clicked = true;
            }
            let approve_center = egui::pos2(
                start_x + 2.0 * step_x + approve_w / 2.0 - layout.button_size / 2.0,
                layout.button_y,
            );
            let deny_center = egui::pos2(
                start_x + 2.0 * step_x + approve_w + layout.gap,
                layout.button_y,
            );
            if shown_is_special {
                let (small, big, accent, tip) = match shown_verb {
                    Some(Verb::Cargo) => (
                        "SPECIAL REQUEST",
                        "ALLOW CARGO",
                        egui::Color32::from_rgb(230, 160, 40),
                        "Write the steps, then run the cargo command in this step.",
                    ),
                    Some(Verb::Run) => (
                        "SPECIAL REQUEST",
                        "ALLOW RUN",
                        egui::Color32::from_rgb(200, 90, 220),
                        "Write the steps, then run the command in this step.",
                    ),
                    Some(Verb::Chmod) => (
                        "SPECIAL REQUEST",
                        "ALLOW CHMOD",
                        egui::Color32::from_rgb(240, 110, 40),
                        "Write the steps, then make the file in this step executable.",
                    ),
                    Some(Verb::AstGrep) => (
                        "SPECIAL REQUEST",
                        "ALLOW RENAME",
                        egui::Color32::from_rgb(90, 200, 220),
                        "Write the steps, including the identifier rename in this step.",
                    ),
                    _ => (
                        "SPECIAL REQUEST",
                        "ALLOW",
                        egui::Color32::GRAY,
                        "Confirm this request.",
                    ),
                };
                if glass_button::wide_allow_button_ui(
                    ui,
                    approve_center,
                    "special_allow",
                    small,
                    big,
                    accent,
                    tip,
                ) {
                    allow_clicked = true;
                }
            } else if glass_button::glass_button_ui(
                ui,
                approve_center,
                2,
                GlassIcon::Confirm,
                "Write every step that is not marked.",
            ) {
                confirmed = true;
            }
            if glass_button::glass_button_ui(
                ui,
                deny_center,
                3,
                GlassIcon::Deny,
                "Write nothing. All steps stay available for retry.",
            ) {
                deny_all_clicked = true;
            }
        }

        // Enter on the keyboard does what clicking the approve slot does:
        // allow on a special step, confirm otherwise. A fresh press only;
        // repeat events are consumed and ignored. Skipped while the
        // edit-title field is (or was, this frame) open, and on the first
        // chain-review frame after a new chain arrives.
        if !title_edit_was_open
            && !self.skip_enter_once
            && !confirmed
            && !allow_clicked
            && !mark_clicked
            && !deny_all_clicked
            && !verify_clicked
        {
            let enter_fresh = ui.input_mut(|i| {
                let has_fresh = i.events.iter().any(|e| matches!(e,
                    egui::Event::Key {
                        key: egui::Key::Enter,
                        pressed: true,
                        repeat: false,
                        modifiers,
                        ..
                    } if *modifiers == egui::Modifiers::NONE
                ));
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
                has_fresh
            });
            if enter_fresh {
                if shown_is_special {
                    allow_clicked = true;
                } else {
                    confirmed = true;
                }
            }
        }
        self.skip_enter_once = false;

        if title_edit_open {
            self.error_line = Some("Enter applies the new name, Esc cancels".to_string());
        } else if verify_clicked {
            if let Some(slot) = self.verified.get_mut(self.shown_step) {
                *slot = !*slot;
            }
        }

        if !title_edit_open && mark_clicked {
            // A merged block marks its partner too, so a marked pair is
            // skipped entirely.
            let partner = chain
                .as_ref()
                .and_then(|c| c.merged_partner(self.shown_step));
            let new_val = !self.marked.get(self.shown_step).copied().unwrap_or(false);
            if let Some(slot) = self.marked.get_mut(self.shown_step) {
                *slot = new_val;
            }
            if let Some(p) = partner {
                if let Some(slot) = self.marked.get_mut(p) {
                    *slot = new_val;
                }
            }
        }

        if !title_edit_open && allow_clicked {
            if let Some(slot) = self.allowed.get_mut(self.shown_step) {
                *slot = true;
            }
            if let Some(c) = chain.clone() {
                try_confirm(self, ui, &c);
            }
            return;
        }

        if !title_edit_open && deny_all_clicked {
            if let Some(c) = chain.clone() {
                let statuses: Vec<StepStatus> = self
                    .marked
                    .iter()
                    .map(|m| {
                        if *m {
                            StepStatus::Marked
                        } else {
                            StepStatus::Denied
                        }
                    })
                    .collect();
                let retry_id = app_core::terminal_router::retry::save_from_chain(&c, &statuses);
                let rep = report::build(&c, &statuses, None);
                let rep = report::with_note(rep, &c.reviewer_note());
                let rep = match retry_id {
                    Some(id) => report::with_retry_trailer(rep, &id),
                    None => rep,
                };
                popup::show("Denied all");
                if !c.no_clipboard {
                    let _ = app_core::clipboard::copy_to_clipboard(&rep);
                }
                app_core::terminal_router::clear_pending(&c);
                c.finish(ChainOutcome::AllDenied);
                self.shown = None;
                self.error_line = None;
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
        }

        if !title_edit_open && confirmed {
            if let Some(c) = chain.clone() {
                try_confirm(self, ui, &c);
            }
        }
    }
}

/// The review window's note field. What the user types here rides along
/// with the clipboard report and with the report sent to the harness, so
/// the model hears a reason without the user leaving the window.
fn draw_note_field(
    this: &mut NecessaryStructForEgui,
    ui: &mut egui::Ui,
    chain: &Option<Arc<Chain>>,
    rect: egui::Rect,
) {
    let Some(c) = chain.as_ref() else {
        return;
    };
    if rect.height() <= 0.0 {
        return;
    }
    // The draft is the source of truth while this window is up; the
    // chain's copy is only written when the draft changes, so a chain
    // swapped in by an edit-title replan doesn't drop what was typed.
    let resp = ui.put(
        rect,
        egui::TextEdit::singleline(&mut this.note_draft)
            .font(egui::TextStyle::Monospace)
            .text_color(NOTE_TEXT)
            .background_color(NOTE_BG)
            .desired_width(rect.width())
            .hint_text(NOTE_HINT),
    );
    if resp.changed() {
        c.set_reviewer_note(&this.note_draft);
    }
    // Arrow keys move between steps; while the note field has the caret
    // they must move the caret instead.
    if resp.has_focus() {
        this.note_has_focus = true;
    } else if this.note_has_focus {
        this.note_has_focus = false;
        // Leaving the field keeps the text: it is still the note for this
        // chain, and it is still what gets copied.
        c.set_reviewer_note(&this.note_draft);
    }
}

/// Commit an edit-title change: re-plan the chain, swap it into the
/// pending slot with replace_pending_if, and (if the swap happened) send
/// Superseded to the waiter. On any error the field stays open with the
/// error on the red line.
fn commit_title_edit(
    this: &mut NecessaryStructForEgui,
    _ui: &mut egui::Ui,
    chain: &Option<Arc<Chain>>,
    step_index: usize,
    text: &str,
) {
    let Some(old) = chain.clone() else {
        return;
    };
    match app_core::chain::play::replan_with_target(&old, step_index, text) {
        Ok(new_chain) => {
            let new_arc = Arc::new(new_chain);
            if app_core::terminal_router::replace_pending_if(&old, new_arc.clone()) {
                old.finish(ChainOutcome::Superseded(
                    app_core::chain::SupersededChain(new_arc.clone()),
                ));
                this.shown = Some(new_arc.clone());
                this.step_tables.clear();
                this.step_full.clear();
                let n = new_arc.steps.len();
                this.visited = vec![false; n];
                this.verified = vec![false; n];
                this.allowed = vec![false; n];
                this.title_edit = None;
                this.error_line = None;
                // The replan built a fresh chain with an empty note. Carry
                // what the user has typed onto it.
                if !this.note_draft.trim().is_empty() {
                    new_arc.set_reviewer_note(&this.note_draft);
                }
            } else {
                // A newer chain displaced this one. Drop the edit quietly.
                this.title_edit = None;
            }
        }
        Err(e) => {
            this.error_line = Some(e);
            this.title_edit = Some((step_index, text.to_string()));
        }
    }
}

/// Why Confirm is currently blocked.
pub struct GateStop {
    pub index: usize,
    pub reason: &'static str,
}

/// The confirm gate, pure so it can be tested. `verbs` must be the same
/// length as `wanted`, `visited`, `verified`, `allowed`; shorter slices
/// are treated as wanted=false for gating purposes only if the caller
/// means so — this function treats a missing entry as wanted (matching
/// `writer::apply`).
/// Which block an arrow key selects. No wrap: stays put at either end.
/// If `current` is not in `ordered`, both keys select the first block.
pub fn step_after_arrow(ordered: &[usize], current: usize, up: bool) -> usize {
    let Some(pos) = ordered.iter().position(|&i| i == current) else {
        return ordered.first().copied().unwrap_or(current);
    };
    if up {
        ordered[pos.saturating_sub(1)]
    } else {
        ordered[(pos + 1).min(ordered.len() - 1)]
    }
}

/// The step numbers the review window shows. Empty `review_indices`
/// means every step; `revealed_all` forces every step even when the
/// chain asked to hide some.
pub fn visible_steps(chain: &Chain, revealed_all: bool) -> Vec<usize> {
    let mut base: Vec<usize> = if revealed_all || chain.review_indices.is_empty() {
        (0..chain.steps.len()).collect()
    } else {
        chain.review_indices.clone()
    };
    // Never show an absorbed create. If its delete wasn't listed, add it
    // so the merged block is always visible when either member would be.
    let mut rescued: Vec<usize> = Vec::new();
    base.retain(|&i| {
        if let Some(parent) = chain.absorbed_by(i) {
            rescued.push(parent);
            false
        } else {
            true
        }
    });
    for d in rescued {
        if !base.contains(&d) {
            base.push(d);
        }
    }
    base.sort_unstable();
    base
}

pub fn confirm_gate(
    verbs: &[Verb],
    wanted: &[bool],
    visited: &[bool],
    verified: &[bool],
    allowed: &[bool],
) -> Option<GateStop> {
    for (i, verb) in verbs.iter().enumerate() {
        if !wanted.get(i).copied().unwrap_or(true) {
            continue;
        }
        if verb.is_special() {
            let a = allowed.get(i).copied().unwrap_or(false);
            if !a {
                return Some(GateStop {
                    index: i,
                    reason: "this step needs the Allow button before confirming",
                });
            }
            let _ = verified;
        } else if matches!(verb, Verb::Remove | Verb::Move | Verb::RemoveDir) {
            if !visited.get(i).copied().unwrap_or(false) {
                return Some(GateStop {
                    index: i,
                    reason: "this step must be shown once before confirming",
                });
            }
        }
    }
    None
}

/// Run the confirm gate and, if it passes, write the chain. Shared by
/// the green Confirm and the wide Allow button.
fn try_confirm(this: &mut NecessaryStructForEgui, ui: &mut egui::Ui, c: &Arc<Chain>) {
    let wanted: Vec<bool> = this.marked.iter().map(|m| !*m).collect();
    let verbs: Vec<Verb> = c.steps.iter().map(|s| s.step.verb).collect();
    if let Some(stop) = confirm_gate(
        &verbs,
        &wanted,
        &this.visited,
        &this.verified,
        &this.allowed,
    ) {
        let display = c.display_index(stop.index);
        this.shown_step = display;
        this.scroll_block_into_view = true;
        this.error_line = Some(format!("step {}: {}", display + 1, stop.reason));
        return;
    }
    match writer::apply_detailed(c, &wanted) {
        Ok(()) => {
            refresh_trust_after_chain_confirm(c, &wanted);
            let statuses: Vec<StepStatus> = wanted
                .iter()
                .map(|w| {
                    if *w {
                        StepStatus::Applied
                    } else {
                        StepStatus::Marked
                    }
                })
                .collect();
            let retry_id = app_core::terminal_router::retry::save_from_chain(c, &statuses);
            let rep = report::build(c, &statuses, None);
            let rep = report::with_note(rep, &c.reviewer_note());
            let rep = match retry_id {
                Some(id) => report::with_retry_trailer(rep, &id),
                None => rep,
            };
            let applied = wanted.iter().filter(|w| **w).count();
            popup::show(&format!("Applied {} step(s)", applied));
            if !c.no_clipboard {
                let _ = app_core::clipboard::copy_to_clipboard(&rep);
            }
            app_core::terminal_router::clear_pending(c);
            c.finish(ChainOutcome::Applied(wanted.clone()));
            this.shown = None;
            this.error_line = None;
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        Err((failed_idx, reason)) => {
            let retry_statuses: Vec<StepStatus> = wanted
                .iter()
                .map(|w| {
                    if *w {
                        StepStatus::Failed
                    } else {
                        StepStatus::Denied
                    }
                })
                .collect();
            let retry_id =
                app_core::terminal_router::retry::save_from_chain(c, &retry_statuses);
            let statuses: Vec<StepStatus> = wanted
                .iter()
                .map(|w| {
                    if *w {
                        StepStatus::Pending
                    } else {
                        StepStatus::Denied
                    }
                })
                .collect();
            let rep = report::build(c, &statuses, Some(reason.as_str()));
            let rep = report::with_note(rep, &c.reviewer_note());
            let rep = match retry_id {
                Some(id) => report::with_retry_trailer(rep, &id),
                None => rep,
            };
            this.error_line = Some(report::build_without_hint(
                c,
                &statuses,
                Some(reason.as_str()),
            ));
            popup::show("Edit failed");
            if !c.no_clipboard {
                let _ = app_core::clipboard::copy_to_clipboard(&rep);
            }
            // Jump to the failing block so the user can see what went
            // stale. A merged pair shows as its delete, so map the failed
            // index through display_index.
            let display_idx = c.display_index(failed_idx);
            let visible = visible_steps(c, this.revealed_all);
            if !visible.contains(&display_idx) {
                this.revealed_all = true;
            }
            this.shown_step = display_idx;
            this.scroll_block_into_view = true;
        }
    }
}

impl NecessaryStructForEgui {
    /// Build both tables for a text pair. The theme is read from the
    /// settings file each time, so a new choice applies to the next step
    /// shown. A failure is printed and gives empty tables.
    fn build_tables(
        &mut self,
        path: &std::path::Path,
        before: &str,
        after: &str,
    ) -> syntax::PairTables {
        let theme = syntax::configured_theme();
        if theme == zap_wire_theme_off() {
            return syntax::PairTables::empty();
        }
        let engine = self.engine.get_or_insert_with(syntax::SyntaxEngine::new);
        match syntax::tables_for_pair(engine, path, before, after, &theme) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("zap: {e}");
                syntax::PairTables::empty()
            }
        }
    }

    fn ensure_step_tables(&mut self, chain: &Chain, step: usize) {
        if self.step_tables.len() != chain.steps.len() {
            self.step_tables = chain.steps.iter().map(|_| None).collect();
        }
        let built = self
            .step_tables
            .get(step)
            .map(|t| t.is_some())
            .unwrap_or(true);
        if built {
            return;
        }
        let Some(s) = chain.steps.get(step) else {
            return;
        };
        let (before, after) = chain.display_texts(step);
        let tables = self.build_tables(&s.path, &before, &after);
        if let Some(slot) = self.step_tables.get_mut(step) {
            *slot = Some(tables);
        }
    }

    fn ensure_step_full(&mut self, chain: &Chain, step: usize) {
        if self.step_full.len() != chain.steps.len() {
            self.step_full = chain.steps.iter().map(|_| None).collect();
        }
        let built = self
            .step_full
            .get(step)
            .map(|t| t.is_some())
            .unwrap_or(true);
        if built {
            return;
        }
        let Some(_s) = chain.steps.get(step) else {
            return;
        };
        let (before, after) = chain.display_texts(step);
        let blocks = app_core::text_diff::process(&app_core::text_diff::pair_lines_full(
            &before, &after,
        ));
        if let Some(slot) = self.step_full.get_mut(step) {
            *slot = Some(blocks);
        }
    }

    fn ensure_surface_full(&mut self, review: &SurfaceReview, step: usize) {
        if self.surface_full.len() != review.files.len() {
            self.surface_full = review.files.iter().map(|_| None).collect();
        }
        let built = self
            .surface_full
            .get(step)
            .map(|t| t.is_some())
            .unwrap_or(true);
        if built {
            return;
        }
        let Some(f) = review.files.get(step) else {
            return;
        };
        let blocks = app_core::text_diff::process(&app_core::text_diff::pair_lines_full(
            &f.old_text,
            &f.new_text,
        ));
        if let Some(slot) = self.surface_full.get_mut(step) {
            *slot = Some(blocks);
        }
    }

    fn ensure_surface_tables(&mut self, review: &SurfaceReview, step: usize) {
        if self.surface_tables.len() != review.files.len() {
            self.surface_tables = review.files.iter().map(|_| None).collect();
        }
        let built = self
            .surface_tables
            .get(step)
            .map(|t| t.is_some())
            .unwrap_or(true);
        if built {
            return;
        }
        let Some(f) = review.files.get(step) else {
            return;
        };
        let tables = self.build_tables(&f.path, &f.old_text, &f.new_text);
        if let Some(slot) = self.surface_tables.get_mut(step) {
            *slot = Some(tables);
        }
    }

    fn draw_surface_review(&mut self, ui: &mut egui::Ui, screen: egui::Rect) {
        let Some(review) = self.shown_surface.clone() else {
            return;
        };

        let file_count = review.files.len();
        let show_blocks = file_count > 1;

        {
            let ordered: Vec<usize> = (0..file_count).collect();
            let up = ui.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)
            });
            let down = ui.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)
            });
            if up || down {
                let next = step_after_arrow(&ordered, self.surface_step, up);
                if next != self.surface_step {
                    self.surface_step = next;
                    self.scroll_block_into_view = true;
                }
            }
        }

        let wrap_width = caption_wrap_width(screen, show_blocks);

        let (caption_galley, caption_color) = if let Some(f) = review.files.get(self.surface_step)
        {
            let n = self.surface_step + 1;
            let text = format!(
                "{} \u{00b7} {n} of {file_count} \u{00b7} {}",
                review.caption,
                f.path.display()
            );
            let g = layout_caption(ui, &text, CAPTION_COLOR, wrap_width);
            (Some(g), CAPTION_COLOR)
        } else {
            (None, CAPTION_COLOR)
        };

        let measured_caption_h = caption_galley
            .as_ref()
            .map(|g| g.size().y)
            .unwrap_or(CAPTION_MIN_H)
            .max(CAPTION_MIN_H);

        let layout = PageLayout::new(screen, true, show_blocks, measured_caption_h, 0.0);

        if let Some(banner_rect) = layout.banner {
            draw_banner(ui, banner_rect, review.kind);
        }

        if let Some(g) = caption_galley {
            ui.painter()
                .galley(layout.caption.left_top(), g, caption_color);
        }

        let label = if self.full_file {
            "changes only"
        } else {
            "full file"
        };
        {
            let copy_rect = egui::Rect::from_min_max(
                layout.caption.left_top(),
                egui::pos2(layout.caption.center().x, layout.caption.bottom()),
            );
            let caption_resp = ui.interact(
                copy_rect,
                egui::Id::new("surface_caption_copy_path"),
                egui::Sense::hover(),
            );
            if caption_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                if ui.input(|i| i.pointer.secondary_clicked()) {
                    if let Some(f) = review.files.get(self.surface_step) {
                        popup::notify_copied("Path", &f.path.display().to_string());
                    }
                }
            }
            caption_resp.on_hover_text("Right-click to copy path");
        }
        if glass_button::pill_ui(
            ui,
            layout.pill_center,
            "full_file_toggle",
            label,
            self.full_file,
            PILL_TIP,
        ) {
            self.full_file = !self.full_file;
            self.scroll_to_change_pending = true;
        }

        if self.full_file {
            self.ensure_surface_full(&review, self.surface_step);
        }
        self.ensure_surface_tables(&review, self.surface_step);
        let blocks: &[app_core::text_diff::DiffRowProcessedForUi] = if self.full_file {
            self.surface_full
                .get(self.surface_step)
                .and_then(|b| b.as_deref())
                .unwrap_or(&[])
        } else {
            review
                .files
                .get(self.surface_step)
                .map(|f| f.rows.as_slice())
                .unwrap_or(&[])
        };

        let scroll_once = self.scroll_to_change_pending;
        self.scroll_to_change_pending = false;
        let right_accent = match review.kind {
            BannerKind::Execute | BannerKind::CargoRun => {
                Some(egui::Color32::from_rgb(200, 90, 220))
            }
            _ => None,
        };

        let tables = self
            .surface_tables
            .get(self.surface_step)
            .and_then(|t| t.as_ref());
        diff_viewer::diff_viewer_ui_no_copy(
            ui,
            layout.viewer,
            blocks,
            diff_viewer::DiffViewerParams {
                move_spans: &[],
                scroll_id: egui::Id::new((
                    "diff_scroll",
                    self.surface_step,
                    self.full_file,
                )),
                scroll_to_change_once: scroll_once,
                right_accent,
                moves: diff_viewer::MoveDisplay::Classic,
                left_colors: tables.map(|t| &t.left),
                right_colors: tables.map(|t| &t.right),
            },
        );

        if show_blocks {
            let col_left = layout.viewer.right() + layout.gap;
            let col_rect = egui::Rect::from_min_max(
                egui::pos2(col_left, layout.viewer.top()),
                egui::pos2(col_left + 56.0, layout.viewer.bottom()),
            );
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(col_rect)
                    .layout(egui::Layout::top_down(egui::Align::LEFT)),
            );
            let block_center_x = layout.block_col_x;
            egui::ScrollArea::vertical()
                .id_salt("surface_block_column")
                .auto_shrink([false, false])
                .show(&mut child, |ui| {
                    ui.add_space(8.0);
                    for i in 0..file_count {
                        let state = if i == self.surface_step {
                            BlockState::Selected
                        } else {
                            BlockState::Normal
                        };
                        let file_name = review
                            .files
                            .get(i)
                            .map(|f| {
                                f.path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| f.path.display().to_string())
                            })
                            .unwrap_or_default();
                        let tip = format!("File {} of {}: {}", i + 1, file_count, file_name);
                        let (row_rect, _) = ui.allocate_exact_size(
                            egui::vec2(col_rect.width(), layout.block_size + 12.0),
                            egui::Sense::hover(),
                        );
                        if self.scroll_block_into_view && i == self.surface_step {
                            ui.scroll_to_rect(row_rect, None);
                        }
                        if glass_button::glass_step_block_ui(
                            ui,
                            egui::pos2(block_center_x, row_rect.center().y),
                            1000 + i,
                            state,
                            None,
                            "",
                            &tip,
                        ) {
                            self.surface_step = i;
                        }
                    }
                    ui.add_space(layout.block_size + 12.0);
                });
        }

        self.scroll_block_into_view = false;

        if close_button::close_button_ui(ui, layout.close_center, CLOSE_TIP) {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        let esc_deny = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let total_w = 2.0 * layout.button_size + layout.gap;
        let start_x = layout.viewer.center().x - total_w / 2.0 + layout.button_size / 2.0;
        let mut confirm_clicked = false;
        let mut deny_clicked = false;
        if glass_button::glass_button_ui(
            ui,
            egui::pos2(start_x, layout.button_y),
            0,
            GlassIcon::Confirm,
            "Write every step that is not marked.",
        ) {
            confirm_clicked = true;
        }
        if glass_button::glass_button_ui(
            ui,
            egui::pos2(start_x + layout.button_size + layout.gap, layout.button_y),
            1,
            GlassIcon::Deny,
            "Write nothing. All steps stay available for retry.",
        ) || esc_deny
        {
            deny_clicked = true;
        }

        if confirm_clicked {
            review.respond(true);
            app_core::terminal_router::clear_surface_review(&review);
            self.shown_surface = None;
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));
        } else if deny_clicked {
            review.respond(false);
            app_core::terminal_router::clear_surface_review(&review);
            self.shown_surface = None;
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }

    fn draw_menu(&mut self, ui: &mut egui::Ui, screen: egui::Rect) {
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.menu_open = false;
            return;
        }
        let close_margin = 20.0;
        let close_center = egui::pos2(screen.right() - close_margin, screen.top() + close_margin);
        if close_button::close_button_ui(ui, close_center, CLOSE_TIP) {
            self.menu_open = false;
        }

        let rect = egui::Rect::from_min_max(
            egui::pos2(screen.left() + 60.0, screen.top() + 60.0),
            egui::pos2(screen.right() - 60.0, screen.bottom() - 60.0),
        );

        ui.painter().rect(
            rect.expand(24.0),
            12.0,
            egui::Color32::from_rgb(24, 24, 28),
            egui::Stroke::new(1.0, egui::Color32::from_gray(60)),
            egui::StrokeKind::Inside,
        );

        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        let ui = &mut child;

        let mut to_remove: Option<usize> = None;
        let mut to_add: Option<PathBuf> = None;
        let mut hidden_to_remove: Option<usize> = None;
        let mut hidden_to_add: Option<String> = None;
        let mut ext_to_remove: Option<usize> = None;
        let mut ext_to_add: Option<String> = None;
        let mut protected_to_remove: Option<usize> = None;
        let mut protected_to_add: Option<String> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.heading("Whitelisted folders");
                ui.add_space(6.0);
                ui.label("Files inside these folders are applied without confirmation.");
                ui.add_space(14.0);

                if self.menu_folders.is_empty() {
                    ui.label(egui::RichText::new("(none)").italics());
                }
                for (i, folder) in self.menu_folders.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(folder.display().to_string());
                        if ui.button("remove").clicked() {
                            to_remove = Some(i);
                        }
                    });
                }

                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.label("add:");
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.menu_draft)
                            .desired_width(500.0)
                            .hint_text("/absolute/path/to/folder or file"),
                    );
                    let submitted =
                        resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.button("add").clicked() || submitted {
                        let raw = self.menu_draft.trim().to_string();
                        if !raw.is_empty() {
                            to_add = Some(PathBuf::from(raw));
                        }
                    }
                });

                if let Some(err) = &self.menu_error {
                    ui.add_space(10.0);
                    ui.colored_label(ERROR_COLOR, err);
                }

                ui.add_space(20.0);
                ui.separator();
                ui.add_space(10.0);
                ui.heading("Hidden files");
                ui.add_space(6.0);
                ui.label("Hidden paths are never shown to the AI.");
                ui.add_space(14.0);

                if self.menu_hidden.is_empty() {
                    ui.label(egui::RichText::new("(none)").italics());
                }
                for (i, entry) in self.menu_hidden.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(entry.clone());
                        if ui.button("remove").clicked() {
                            hidden_to_remove = Some(i);
                        }
                    });
                }

                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.label("add:");
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.menu_hidden_draft)
                            .desired_width(500.0)
                            .hint_text("absolute path, ~/path or a bare name"),
                    );
                    let submitted =
                        resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.button("add").clicked() || submitted {
                        let raw = self.menu_hidden_draft.trim().to_string();
                        if !raw.is_empty() {
                            hidden_to_add = Some(raw);
                        }
                    }
                });

                if let Some(err) = &self.menu_hidden_error {
                    ui.add_space(10.0);
                    ui.colored_label(ERROR_COLOR, err);
                }

                ui.add_space(20.0);
                ui.separator();
                ui.add_space(10.0);
                ui.heading("Allowed extensions");
                ui.add_space(6.0);
                ui.label("When this list has entries, only these extensions may be written by create, replace, overwrite and append. Empty or missing allows every extension.");
                ui.add_space(14.0);

                if self.menu_extensions.is_empty() {
                    ui.label(egui::RichText::new("(all extensions allowed)").italics());
                }
                for (i, entry) in self.menu_extensions.iter().enumerate() {
                    let label = if entry == app_core::chain::whitelist::NO_EXTENSION_TOKEN {
                        "no extension".to_string()
                    } else {
                        format!(".{}", entry)
                    };
                    ui.horizontal(|ui| {
                        ui.label(label);
                        if ui.button("remove").clicked() {
                            ext_to_remove = Some(i);
                        }
                    });
                }

                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.label("add:");
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.menu_extensions_draft)
                            .desired_width(500.0)
                            .hint_text("rs, md, toml, sh — or leave empty for no extension"),
                    );
                    let submitted =
                        resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.button("add").clicked() || submitted {
                        let raw = self.menu_extensions_draft.trim().to_string();
                        ext_to_add = Some(raw);
                    }
                });

                if let Some(err) = &self.menu_extensions_error {
                    ui.add_space(10.0);
                    ui.colored_label(ERROR_COLOR, err);
                }

                ui.add_space(20.0);
                ui.separator();
                ui.add_space(10.0);
                ui.heading("Protected files");
                ui.add_space(6.0);
                ui.label("A protected file is always reviewed, even inside a whitelisted folder, and can only be edited in a paste of its own. A bare name like HUMAN_DECISIONS protects every file with that name, whatever its extension.");
                ui.add_space(14.0);

                if self.menu_protected.is_empty() {
                    ui.label(egui::RichText::new("(none)").italics());
                }
                for (i, entry) in self.menu_protected.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(entry.clone());
                        if ui.button("remove").clicked() {
                            protected_to_remove = Some(i);
                        }
                    });
                }

                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.label("add:");
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.menu_protected_draft)
                            .desired_width(500.0)
                            .hint_text("absolute path, ~/path or a bare name"),
                    );
                    let submitted =
                        resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.button("add").clicked() || submitted {
                        let raw = self.menu_protected_draft.trim().to_string();
                        if !raw.is_empty() {
                            protected_to_add = Some(raw);
                        }
                    }
                });

                if let Some(err) = &self.menu_protected_error {
                    ui.add_space(10.0);
                    ui.colored_label(ERROR_COLOR, err);
                }
            });

        if let Some(i) = to_remove {
            self.menu_folders.remove(i);
            match app_core::chain::whitelist::save(&self.menu_folders) {
                Ok(()) => self.menu_error = None,
                Err(e) => self.menu_error = Some(e),
            }
        }

        if let Some(path) = to_add {
            match app_core::chain::whitelist::validate_add(&path) {
                Ok(canon) => {
                    if self.menu_folders.contains(&canon) {
                        self.menu_error = Some("already in the list".to_string());
                    } else {
                        self.menu_folders.push(canon);
                        match app_core::chain::whitelist::save(&self.menu_folders) {
                            Ok(()) => {
                                self.menu_error = None;
                                self.menu_draft.clear();
                            }
                            Err(e) => self.menu_error = Some(e),
                        }
                    }
                }
                Err(e) => self.menu_error = Some(e),
            }
        }

        if let Some(i) = hidden_to_remove {
            self.menu_hidden.remove(i);
            match app_core::chain::whitelist::save_hidden(&self.menu_hidden) {
                Ok(()) => self.menu_hidden_error = None,
                Err(e) => self.menu_hidden_error = Some(e),
            }
        }

        if let Some(raw) = hidden_to_add {
            match app_core::chain::whitelist::validate_hidden_entry(&raw) {
                Ok(entry) => {
                    if self.menu_hidden.contains(&entry) {
                        self.menu_hidden_error = Some("already in the list".to_string());
                    } else {
                        self.menu_hidden.push(entry);
                        match app_core::chain::whitelist::save_hidden(&self.menu_hidden) {
                            Ok(()) => {
                                self.menu_hidden_error = None;
                                self.menu_hidden_draft.clear();
                            }
                            Err(e) => self.menu_hidden_error = Some(e),
                        }
                    }
                }
                Err(e) => self.menu_hidden_error = Some(e),
            }
        }

        if let Some(i) = protected_to_remove {
            self.menu_protected.remove(i);
            match app_core::chain::protected::save(&self.menu_protected) {
                Ok(()) => self.menu_protected_error = None,
                Err(e) => self.menu_protected_error = Some(e),
            }
        }

        if let Some(raw) = protected_to_add {
            match app_core::chain::protected::validate_entry(&raw) {
                Ok(entry) => {
                    if self.menu_protected.contains(&entry) {
                        self.menu_protected_error = Some("already in the list".to_string());
                    } else {
                        self.menu_protected.push(entry);
                        match app_core::chain::protected::save(&self.menu_protected) {
                            Ok(()) => {
                                self.menu_protected_error = None;
                                self.menu_protected_draft.clear();
                            }
                            Err(e) => self.menu_protected_error = Some(e),
                        }
                    }
                }
                Err(e) => self.menu_protected_error = Some(e),
            }
        }

        if let Some(i) = ext_to_remove {
            self.menu_extensions.remove(i);
            match app_core::chain::whitelist::save_extensions(&self.menu_extensions) {
                Ok(()) => self.menu_extensions_error = None,
                Err(e) => self.menu_extensions_error = Some(e),
            }
        }

        if let Some(raw) = ext_to_add {
            match app_core::chain::whitelist::validate_extension_entry(&raw) {
                Ok(entry) => {
                    if self.menu_extensions.iter().any(|e| e == &entry) {
                        self.menu_extensions_error = Some("already in the list".to_string());
                    } else {
                        self.menu_extensions.push(entry);
                        match app_core::chain::whitelist::save_extensions(&self.menu_extensions) {
                            Ok(()) => {
                                self.menu_extensions_error = None;
                                self.menu_extensions_draft.clear();
                            }
                            Err(e) => self.menu_extensions_error = Some(e),
                        }
                    }
                }
                Err(e) => self.menu_extensions_error = Some(e),
            }
        }
    }
}

pub struct CtxForActuallyDrawing<'a> {
    pub ui: &'a mut egui::Ui,
}

fn refresh_trust_after_chain_confirm(chain: &Chain, wanted: &[bool]) {
    use std::collections::HashSet;

    let has_move_or_remove = chain
        .steps
        .iter()
        .any(|s| matches!(s.step.verb, Verb::Move | Verb::Rename | Verb::Remove));

    for (i, step) in chain.steps.iter().enumerate() {
        if !wanted.get(i).copied().unwrap_or(true) {
            continue;
        }
        match step.step.verb {
            Verb::Move | Verb::Rename => {
                if let Some(dest) = &step.dest {
                    app_core::run_trust::rename(&step.path, dest);
                    app_core::terminal_router::file_trust::remove_approval(&step.path);
                    let from_root = app_core::surface::project_root(&step.path);
                    let to_root = app_core::surface::project_root(dest);
                    match (from_root, to_root) {
                        (Some(fr), Some(tr)) if fr == tr => {
                            app_core::trust::rename_in_record(&fr, &step.path, dest);
                        }
                        (Some(fr), _) => {
                            app_core::trust::remove_from_record(&fr, &step.path);
                        }
                        _ => {}
                    }
                }
            }
            Verb::Remove | Verb::RemoveDir => {
                app_core::run_trust::remove_all_at_path(&step.path);
                app_core::terminal_router::file_trust::remove_approval(&step.path);
                if let Some(root) = app_core::surface::project_root(&step.path) {
                    app_core::trust::remove_from_record(&root, &step.path);
                }
            }
            _ => {}
        }
    }

    // Approvals for .sh / .toml files. The key is the content the chain
    // writes, so record the final write per file, honoring `wanted`. A
    // marked step was not written, so it records nothing.
    let writes = chain.final_writes(wanted);
    let _ = app_core::terminal_router::file_trust::record_approved(&writes);

    if has_move_or_remove {
        return;
    }

    // Surface refresh: only files the chain actually writes, taken from
    // final_writes so a chmod (which puts the file in snapshots without
    // changing its text) cannot re-trust an out-of-band edit to a
    // build.rs.
    let writes = chain.final_writes(wanted);
    let mut roots: HashSet<PathBuf> = HashSet::new();
    for (path, _) in &writes {
        if let Some(root) = app_core::surface::project_root(path) {
            roots.insert(root);
        }
    }

    for root in roots {
        let Some(mut record) = app_core::trust::load(&root) else {
            continue;
        };
        let written: Vec<(PathBuf, String)> = writes
            .iter()
            .filter(|(p, _)| {
                app_core::surface::project_root(p).as_deref() == Some(root.as_path())
            })
            .cloned()
            .collect();
        if app_core::trust::refresh_after_chain_confirm(&mut record, &written) {
            let _ = app_core::trust::save(&record);
        }
    }
}

fn zap_wire_theme_off() -> &'static str {
    "off"
}
#[cfg(test)]
mod tests {
    use super::*;

    const ALL_VERBS: [Verb; 13] = Verb::ALL;

    #[test]
    fn every_verb_has_a_two_letter_glyph() {
        for v in ALL_VERBS {
            let g = verb_glyph(v);
            let chars: Vec<char> = g.chars().collect();
            assert_eq!(chars.len(), 2, "glyph {g:?}");
            assert_ne!(chars[0], chars[1], "glyph {g:?}");
            assert!(chars.iter().all(|c| c.is_ascii_lowercase()), "glyph {g:?}");
        }
    }

    #[test]
    fn verbs_with_different_accents_have_different_glyphs() {
        for a in ALL_VERBS {
            for b in ALL_VERBS {
                if verb_accent(a) != verb_accent(b) {
                    assert_ne!(verb_glyph(a), verb_glyph(b));
                }
            }
        }
    }

    #[test]
    fn banner_title_gives_chmod_for_chmod() {
        assert_eq!(banner_title(BannerKind::Exec), "CHMOD REQUEST");
    }

    #[test]
    fn banner_title_gives_move_for_move() {
        assert_eq!(banner_title(BannerKind::Move), "MOVE REQUEST");
    }

    #[test]
    fn gate_stops_at_un_allowed_wanted_special_step() {
        let verbs = [Verb::Create, Verb::Cargo];
        let wanted = [true, true];
        let visited = [true, true];
        let verified = [false, true];
        let allowed = [false, false];
        let stop = confirm_gate(&verbs, &wanted, &visited, &verified, &allowed);
        assert_eq!(stop.unwrap().index, 1);
    }

    #[test]
    fn gate_passes_once_special_step_is_allowed() {
        let verbs = [Verb::Cargo];
        let wanted = [true];
        let visited = [true];
        let verified = [true];
        let allowed = [true];
        assert!(confirm_gate(&verbs, &wanted, &visited, &verified, &allowed).is_none());
    }

    #[test]
    fn gate_passes_special_step_with_only_allow_no_verify() {
        // The wide ALLOW button is enough on its own. Verify is not
        // required before confirming a special step.
        let verbs = [Verb::Run];
        let wanted = [true];
        let visited = [true];
        let verified = [false];
        let allowed = [true];
        assert!(confirm_gate(&verbs, &wanted, &visited, &verified, &allowed).is_none());
    }

    #[test]
    fn gate_stops_at_un_allowed_special_step_even_if_verified() {
        let verbs = [Verb::Run];
        let wanted = [true];
        let visited = [true];
        let verified = [true];
        let allowed = [false];
        let stop = confirm_gate(&verbs, &wanted, &visited, &verified, &allowed);
        assert_eq!(stop.unwrap().index, 0);
    }

    #[test]
    fn gate_stops_at_unvisited_delete() {
        let verbs = [Verb::Remove];
        let wanted = [true];
        let visited = [false];
        let verified = [false];
        let allowed = [false];
        let stop = confirm_gate(&verbs, &wanted, &visited, &verified, &allowed);
        assert_eq!(stop.unwrap().index, 0);
    }

    #[test]
    fn gate_ignores_marked_steps() {
        let verbs = [Verb::Chmod, Verb::Create];
        let wanted = [false, true];
        let visited = [false, true];
        let verified = [false, false];
        let allowed = [false, false];
        assert!(confirm_gate(&verbs, &wanted, &visited, &verified, &allowed).is_none());
    }

    #[test]
    fn astgrep_is_gated_like_a_special_verb() {
        let verbs = [Verb::AstGrep];
        let wanted = [true];
        let visited = [true];
        let stop = confirm_gate(&verbs, &wanted, &visited, &[false], &[false]);
        assert_eq!(stop.expect("stop").index, 0);
        // Allow alone is enough.
        assert!(confirm_gate(&verbs, &wanted, &visited, &[false], &[true]).is_none());
        assert!(confirm_gate(&verbs, &wanted, &visited, &[true], &[true]).is_none());
    }

    #[test]
    fn astgrep_has_the_ag_glyph_and_the_rename_banner_colors() {
        assert_eq!(verb_glyph(Verb::AstGrep), "ag");
        assert_eq!(verb_accent(Verb::AstGrep), verb_accent(Verb::Rename));
        assert_eq!(verb_word(Verb::AstGrep), "astgrep");
    }

    #[test]
    fn visible_steps_empty_field_shows_all() {
        // A chain whose review_indices is empty shows every step, unless
        // revealed_all is set, which also shows every step. Both cases
        // must round-trip.
        let mut chain = crate::test_helpers::dummy_chain(3);
        chain.review_indices.clear();
        assert_eq!(visible_steps(&chain, false), vec![0, 1, 2]);
        assert_eq!(visible_steps(&chain, true), vec![0, 1, 2]);
    }

    #[test]
    fn visible_steps_set_field_shows_those() {
        let mut chain = crate::test_helpers::dummy_chain(4);
        chain.review_indices = vec![0, 2];
        assert_eq!(visible_steps(&chain, false), vec![0, 2]);
        assert_eq!(visible_steps(&chain, true), vec![0, 1, 2, 3]);
    }

    #[test]
    fn step_after_arrow_stops_at_ends() {
        let ordered = vec![0, 1, 2, 3];
        assert_eq!(step_after_arrow(&ordered, 0, true), 0);
        assert_eq!(step_after_arrow(&ordered, 3, false), 3);
    }

    #[test]
    fn step_after_arrow_walks_middle() {
        let ordered = vec![0, 1, 2, 3];
        assert_eq!(step_after_arrow(&ordered, 1, true), 0);
        assert_eq!(step_after_arrow(&ordered, 1, false), 2);
        assert_eq!(step_after_arrow(&ordered, 2, true), 1);
        assert_eq!(step_after_arrow(&ordered, 2, false), 3);
    }

    #[test]
    fn step_after_arrow_selects_first_when_current_not_in_ordered() {
        let ordered = vec![3, 5, 7];
        assert_eq!(step_after_arrow(&ordered, 0, true), 3);
        assert_eq!(step_after_arrow(&ordered, 0, false), 3);
        assert_eq!(step_after_arrow(&ordered, 100, true), 3);
        assert_eq!(step_after_arrow(&ordered, 100, false), 3);
    }

    #[test]
    fn step_after_arrow_single_block_never_moves() {
        let ordered = vec![5];
        assert_eq!(step_after_arrow(&ordered, 5, true), 5);
        assert_eq!(step_after_arrow(&ordered, 5, false), 5);
    }

    #[test]
    fn step_after_arrow_empty_returns_current() {
        assert_eq!(step_after_arrow(&[], 2, true), 2);
        assert_eq!(step_after_arrow(&[], 2, false), 2);
    }
}
