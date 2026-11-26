use app_core::controller::Controller;
use eframe::egui;

#[derive(Default)]
pub struct SettingsModal {
    open: bool,
    key_input: String,
    /// (is_error, text)
    message: Option<(bool, String)>,
}

impl SettingsModal {
    pub fn open(&mut self) {
        self.open = true;
        self.key_input.clear();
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

                if let Some((is_error, text)) = &self.message {
                    let color = if *is_error {
                        egui::Color32::LIGHT_RED
                    } else {
                        egui::Color32::LIGHT_GREEN
                    };
                    ui.colored_label(color, text);
                }
            });

        self.open = open && !close_clicked;
        if !self.open {
            // Don't keep the typed key around once the window is closed.
            self.key_input.clear();
        }
    }
}
