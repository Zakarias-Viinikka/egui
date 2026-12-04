use app_core::controller::Controller;
use eframe::egui;

#[derive(Default)]
pub struct SettingsModal {
    open: bool,
    key_input: String,
    gemini_input: String,
    prompt_input: String,
    prompt_loaded: bool,
    /// The slider's value while the window is open.
    font_size: f32,
    font_loaded: bool,
    /// (is_error, text)
    message: Option<(bool, String)>,
}

impl SettingsModal {
    pub fn open(&mut self) {
        self.open = true;
        self.key_input.clear();
        self.gemini_input.clear();
        self.prompt_loaded = false;
        self.font_loaded = false;
        self.message = None;
    }

    pub fn draw(&mut self, ctx: &egui::Context, controller: &mut Controller) {
        if !self.open {
            return;
        }
        let mut open = true;
        let mut close_clicked = false;
        egui::Window::new("Settings")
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

                ui.label("DeepSeek API key");
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.key_input)
                        .password(true)
                        .desired_width(340.0)
                        .hint_text("paste your key here"),
                );
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.add_space(4.0);
                if controller.has_api_key() {
                    ui.weak("A key is set. Saving a new one replaces it.");
                } else {
                    ui.weak("No key set.");
                }
                ui.weak(format!(
                    "Stored outside the project, in {}",
                    controller.api_key_location()
                ));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let can_save = !self.key_input.trim().is_empty();
                    let clicked = ui
                        .add_enabled(can_save, egui::Button::new("Save"))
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
                    if ui.button("Close").clicked() {
                        close_clicked = true;
                    }
                });
                ui.separator();
                ui.label("Gemini API key");
                let gemini_field = ui.add(
                    egui::TextEdit::singleline(&mut self.gemini_input)
                        .password(true)
                        .desired_width(340.0)
                        .hint_text("paste your Gemini key here"),
                );
                let gemini_enter = gemini_field.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.add_space(4.0);
                if controller.has_gemini_api_key() {
                    ui.weak("A Gemini key is set. Saving a new one replaces it.");
                } else {
                    ui.weak("No Gemini key set.");
                }
                ui.weak(format!(
                    "Stored outside the project, in {}",
                    controller.gemini_api_key_location()
                ));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let can_save = !self.gemini_input.trim().is_empty();
                    let clicked = ui
                        .add_enabled(can_save, egui::Button::new("Save Gemini key"))
                        .clicked();
                    if (clicked || gemini_enter) && can_save {
                        match controller.save_gemini_api_key(&self.gemini_input) {
                            Ok(()) => {
                                self.gemini_input.clear();
                                self.message =
                                    Some((false, "Gemini key saved.".to_string()));
                            }
                            Err(error) => self.message = Some((true, error)),
                        }
                    }
                });
                ui.separator();
                ui.label("System prompt");
                ui.weak("Sent as the first message on every request. Empty means no system prompt.");
                ui.add(
                    egui::TextEdit::multiline(&mut self.prompt_input)
                        .desired_rows(6)
                        .desired_width(340.0)
                        .hint_text("write the system prompt here"),
                );
                ui.weak(format!(
                    "Stored in {}",
                    controller.system_prompt_location()
                ));
                ui.add_space(4.0);
                if ui.button("Save prompt").clicked() {
                    match controller.save_system_prompt(&self.prompt_input) {
                        Ok(()) => {
                            self.message =
                                Some((false, "System prompt saved.".to_string()));
                        }
                        Err(error) => self.message = Some((true, error)),
                    }
                }
                ui.separator();
                ui.label("Font size");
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
                ui.weak(format!(
                    "Saved in {}",
                    controller.font_size_location()
                ));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button("Save size").clicked() {
                        match controller.save_font_size(self.font_size) {
                            Ok(()) => {
                                self.message =
                                    Some((false, "Font size saved.".to_string()));
                            }
                            Err(error) => self.message = Some((true, error)),
                        }
                    }
                    if ui.button("Reset").clicked() {
                        self.font_size = app_core::settings::FONT_SIZE_DEFAULT;
                        controller.preview_font_size(self.font_size);
                    }
                });
                if let Some((is_error, text)) = &self.message {
                    let color = if *is_error {
                        egui::Color32::LIGHT_RED
                    } else {
                        egui::Color32::LIGHT_GREEN
                    };
                    ui.colored_label(color, text);
                }
                });
            });
        self.open = open && !close_clicked;
        if !self.open {
            // Don't keep the typed keys around once the window is closed.
            self.key_input.clear();
            self.gemini_input.clear();
        }
    }
}