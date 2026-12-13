use app_core::controller::Controller;
use eframe::egui;
use every_page_ever::MainPages::HomePage::view::HomePageState;

/*
 *** Egui requires a struct that implements eframe::App ***
 *
 * i don't think it cares how you actually drawing the thing, but it needs a struct that implements that
 *
 * ---
 *
 * eframe::App implements ui, which provides the ui signature, which is what's needed to actaully draw
 *
 * ---
 *
 *
 * egui::CentralPanel::default().show(ui, |ui| {
 *  // put code here to use ui to draw
 * });
 *
 * ---
 *
 * it might be unecessary but i put the code that actually
 * draws as a trait on the struct egui requires anyway.
 *
 *
 */

pub struct NecessaryStructForEgui {
    controller: Controller,
    home: HomePageState,
}

impl NecessaryStructForEgui {
    pub fn new(ctx: egui::Context) -> Self {
        let repaint = std::sync::Arc::new(move || ctx.request_repaint());
        let mut home = HomePageState::default();
        // Ready to type the moment it opens.
        home.request_chatbox_focus();
        Self {
            controller: Controller::new(repaint),
            home,
        }
    }
}

impl eframe::App for NecessaryStructForEgui {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.controller.poll();
        let focused = ui.ctx().input(|i| i.focused);
        self.controller.set_app_focused(focused);
        every_page_ever::ReusableComponents::theme::apply(ui.ctx());
        apply_font_size(ui.ctx(), self.controller.font_size());
        let ctx = CtxForActuallyDrawing {
            ui,
            controller: &mut self.controller,
            home: &mut self.home,
        };
        Self::literally_draw_the_page(ctx);
    }
}

/// Sets the text styles to the saved size. Called every frame because it is
/// cheap and a change has to show up immediately; a style that hasn't
/// changed is left alone.
fn apply_font_size(ctx: &egui::Context, size: f32) {
    // `all_styles_mut` covers every theme, so switching theme doesn't drop
    // the size. The mutation is skipped when nothing differs, because it
    // runs every frame.
    ctx.all_styles_mut(|style| {
        for font in [
            egui::TextStyle::Body,
            egui::TextStyle::Button,
            egui::TextStyle::Small,
            egui::TextStyle::Heading,
            egui::TextStyle::Monospace,
        ] {
            let want = if font == egui::TextStyle::Heading {
                size * 1.4
            } else {
                size
            };
            if let Some(existing) = style.text_styles.get(&font) {
                if (existing.size - want).abs() > 0.01 {
                    // The family is kept as it is: the theme puts every style
                    // in the monospace family, and this only changes the size.
                    style
                        .text_styles
                        .insert(font, egui::FontId::new(want, existing.family.clone()));
                }
            }
        }
    });
}

pub trait LiterallyDrawThePage {
    fn literally_draw_the_page(ctx: CtxForActuallyDrawing);
}

impl LiterallyDrawThePage for NecessaryStructForEgui {
    fn literally_draw_the_page<'a>(ctx: CtxForActuallyDrawing<'a>) {
        every_page_ever::MainPages::HomePage::view::draw(ctx.ui, ctx.home, ctx.controller);
    }
}

pub struct CtxForActuallyDrawing<'a> {
    pub ui: &'a mut egui::Ui,
    pub controller: &'a mut Controller,
    pub home: &'a mut HomePageState,
}
