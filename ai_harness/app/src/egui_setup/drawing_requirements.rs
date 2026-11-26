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
        Self {
            controller: Controller::new(repaint),
            home: HomePageState::default(),
        }
    }
}

impl eframe::App for NecessaryStructForEgui {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.controller.poll();
        let ctx = CtxForActuallyDrawing {
            ui,
            controller: &mut self.controller,
            home: &mut self.home,
        };
        Self::literally_draw_the_page(ctx);
    }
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
