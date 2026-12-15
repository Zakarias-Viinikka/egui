use app_core::controller::Controller;
use eframe::egui;

use crate::ReusableComponents::theme;

#[derive(Default)]
pub struct SettingsModal {
    open: bool,
    key_input: String,
    tavily_input: String,
    prompt_input: String,
    prompt_loaded: bool,
    /// The slider's value while the window is open.
    font_size: f32,
    font_loaded: bool,
    /// (is_error, text)
    message: Option<(bool, String)>,
    /// The error stats window, opened from the stats button.
    stats_open: bool,
}

impl SettingsModal {
    pub fn open(&mut self) {
        self.open = true;
        self.key_input.clear();
        self.tavily_input.clear();
        self.prompt_loaded = false;
        self.font_loaded = false;
        self.message = None;
    }

    pub fn draw(&mut self, ctx: &egui::Context, controller: &mut Controller) {
        self.draw_stats(ctx, controller);
        if !self.open {
            return;
        }
        let mut open = true;
        let mut close_clicked = false;
        // The window's title is the one strip the theme can't reach, so it is
        // built here: the same small spaced capitals the section labels use.
        let title_size = ctx
            .style_of(egui::Theme::Dark)
            .text_styles
            .get(&egui::TextStyle::Body)
            .map(|font| font.size)
            .unwrap_or(app_core::settings::FONT_SIZE_DEFAULT)
            * 0.72;
        let title = egui::RichText::new("SETTINGS")
            .size(title_size)
            .extra_letter_spacing(title_size * 0.16)
            .color(theme::DIM);
        egui::Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("settings_scroll")
                    .max_height(500.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                if !self.prompt_loaded {
                    self.prompt_input = controller.system_prompt().to_string();
                    self.prompt_loaded = true;
                }

                theme::section(ui, "DeepSeek API key");
                ui.add_space(4.0);
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.key_input)
                        .password(true)
                        .desired_width(f32::INFINITY)
                        .hint_text("paste your key here"),
                );
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.add_space(4.0);
                if controller.has_api_key() {
                    settings_note(ui, "A key is set. Saving a new one replaces it.");
                } else {
                    settings_note(ui, "No key set.");
                }
                settings_note(
                    ui,
                    &format!(
                        "Stored outside the project, in {}",
                        controller.api_key_location()
                    ),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let can_save = !self.key_input.trim().is_empty();
                    let clicked = ui
                        .add_enabled_ui(can_save, |ui| {
                            settings_button(ui, "save", theme::FG)
                        })
                        .inner
                        .clicked();
                    if (clicked || enter) && can_save {
                        match controller.save_api_key(&self.key_input) {
                            Ok(()) => {
                                self.key_input.clear();
                                self.message = Some((false, "Key saved.".to_string()));
                            }
                            Err(error) => self.message = Some((true, error)),
                        }
                    }
                    if settings_button(ui, "close", theme::DIM).clicked() {
                        close_clicked = true;
                    }
                });
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);

                theme::section(ui, "Tavily API key");
                ui.add_space(4.0);
                let tavily_field = ui.add(
                    egui::TextEdit::singleline(&mut self.tavily_input)
                        .password(true)
                        .desired_width(f32::INFINITY)
                        .hint_text("paste your Tavily key here"),
                );
                let tavily_enter = tavily_field.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.add_space(4.0);
                if controller.has_tavily_api_key() {
                    settings_note(ui, "A Tavily key is set. Saving a new one replaces it.");
                } else {
                    settings_note(ui, "No Tavily key set.");
                }
                settings_note(
                    ui,
                    &format!(
                        "Stored outside the project, in {}",
                        controller.tavily_api_key_location()
                    ),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let can_save = !self.tavily_input.trim().is_empty();
                    let clicked = ui
                        .add_enabled_ui(can_save, |ui| {
                            settings_button(ui, "save tavily key", theme::FG)
                        })
                        .inner
                        .clicked();
                    if (clicked || tavily_enter) && can_save {
                        match controller.save_tavily_api_key(&self.tavily_input) {
                            Ok(()) => {
                                self.tavily_input.clear();
                                self.message =
                                    Some((false, "Tavily key saved.".to_string()));
                            }
                            Err(error) => self.message = Some((true, error)),
                        }
                    }
                });
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);

                theme::section(ui, "System prompt");
                ui.add_space(4.0);
                settings_note(
                    ui,
                    "Sent as the first message on every request. Empty means no system prompt.",
                );
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::multiline(&mut self.prompt_input)
                        .desired_rows(6)
                        .desired_width(f32::INFINITY)
                        .hint_text("write the system prompt here"),
                );
                ui.add_space(4.0);
                settings_note(
                    ui,
                    &format!("Stored in {}", controller.system_prompt_location()),
                );
                ui.add_space(4.0);
                if settings_button(ui, "save prompt", theme::FG).clicked() {
                    match controller.save_system_prompt(&self.prompt_input) {
                        Ok(()) => {
                            self.message =
                                Some((false, "System prompt saved.".to_string()));
                        }
                        Err(error) => self.message = Some((true, error)),
                    }
                }
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);

                theme::section(ui, "Font size");
                ui.add_space(4.0);
                if !self.font_loaded {
                    self.font_size = controller.font_size();
                    self.font_loaded = true;
                }
                let mut size = self.font_size;
                let slider = ui.add(
                    egui::Slider::new(
                        &mut size,
                        app_core::settings::FONT_SIZE_MIN
                            ..=app_core::settings::FONT_SIZE_MAX,
                    )
                    .step_by(1.0)
                    .suffix(" px"),
                );
                if slider.changed() {
                    self.font_size = size;
                    // Applied on drag so the change is visible behind the
                    // window, but not saved until the button is pressed.
                    controller.preview_font_size(size);
                }
                ui.add_space(4.0);
                settings_note(
                    ui,
                    &format!("Saved in {}", controller.font_size_location()),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if settings_button(ui, "save size", theme::FG).clicked() {
                        match controller.save_font_size(self.font_size) {
                            Ok(()) => {
                                self.message =
                                    Some((false, "Font size saved.".to_string()));
                            }
                            Err(error) => self.message = Some((true, error)),
                        }
                    }
                    if settings_button(ui, "reset", theme::DIM).clicked() {
                        self.font_size = app_core::settings::FONT_SIZE_DEFAULT;
                        controller.preview_font_size(self.font_size);
                    }
                });
                if let Some((is_error, text)) = &self.message {
                    let color = if *is_error { theme::RED } else { theme::OK };
                    let size = theme::small_size(ui);
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(text).size(size).color(color));
                }
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if settings_button(ui, "error stats", theme::SUBAGENT).clicked() {
                        self.stats_open = true;
                    }
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            if settings_button(ui, "close", theme::DIM).clicked() {
                                close_clicked = true;
                            }
                        },
                    );
                });
                });
            });
        self.open = open && !close_clicked;
        if !self.open {
            // Don't keep the typed keys around once the window is closed.
            self.key_input.clear();
            self.tavily_input.clear();
        }
    }
}

impl SettingsModal {
    /// The stats window: one row per kind of slip, highest count first.
    fn draw_stats(&mut self, ctx: &egui::Context, controller: &Controller) {
        if !self.stats_open {
            return;
        }
        let mut open = true;
        let title_size = ctx
            .style_of(egui::Theme::Dark)
            .text_styles
            .get(&egui::TextStyle::Body)
            .map(|font| font.size)
            .unwrap_or(app_core::settings::FONT_SIZE_DEFAULT)
            * 0.72;
        let title = egui::RichText::new("ERROR STATS")
            .size(title_size)
            .extra_letter_spacing(title_size * 0.16)
            .color(theme::DIM);
        egui::Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                let rows = controller.error_stats();
                if rows.is_empty() {
                    settings_note(ui, "nothing counted yet.");
                } else {
                    let size = theme::small_size(ui);
                    let width = 220.0;
                    ui.set_min_width(width);
                    for (kind, n) in &rows {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(kind).size(size).color(theme::FG),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(n.to_string())
                                            .size(size)
                                            .color(theme::SUBAGENT),
                                    );
                                },
                            );
                        });
                    }
                    let total: u32 = rows.iter().map(|(_, n)| *n).sum();
                    ui.separator();
                    settings_note(ui, &format!("total: {total}"));
                }
                ui.add_space(4.0);
                settings_note(
                    ui,
                    &format!("Saved in {}", controller.error_stats_location()),
                );
            });
        self.stats_open = open;
    }
}

/// A button in the settings window: a hairline box around small text, the
/// only kind of button the mock draws.
fn settings_button(ui: &mut egui::Ui, label: &str, color: egui::Color32) -> egui::Response {
    let size = theme::small_size(ui);
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(size).color(color))
            .stroke(egui::Stroke::new(1.0, theme::LINE2)),
    )
}

/// A line of explanation under a field: small and quiet, since it is there to
/// be read once.
fn settings_note(ui: &mut egui::Ui, text: &str) {
    let size = theme::small_size(ui);
    ui.label(egui::RichText::new(text).size(size).color(theme::FAINT));
}