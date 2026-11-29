use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};

#[derive(Component)]
pub struct Spinner {
    pub radius: f32,
    pub angle: f32,
    pub speed: f32,
}

pub fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);

    commands.spawn((
        Spinner {
            radius: 150.0,
            angle: 0.0,
            speed: 2.0,
        },
        Transform::default(),
    ));
}

pub fn update_spinner(time: Res<Time>, mut spinners: Query<(&mut Spinner, &mut Transform)>) {
    for (mut spinner, mut transform) in &mut spinners {
        // REMOVED the min(0.05) cap. 
        // Capping delta time causes the dot to "stutter" because it artificially 
        // slows down during a frame hitch, then speeds up again.
        let dt = time.delta_secs();
        spinner.angle += spinner.speed * dt;

        transform.translation.x = spinner.radius * spinner.angle.cos();
        transform.translation.y = spinner.radius * spinner.angle.sin();
    }
}

pub fn draw_spinner(spinners: Query<(&Spinner, &Transform)>, mut gizmos: Gizmos) {
    for (spinner, transform) in &spinners {
        let segments = 128;
        let points: Vec<Vec2> = (0..=segments)
            .map(|i| {
                let angle = std::f32::consts::TAU * (i as f32 / segments as f32);
                Vec2::new(angle.cos() * spinner.radius, angle.sin() * spinner.radius)
            })
            .collect();
        gizmos.linestrip_2d(points, Color::srgba(0.6, 0.6, 0.6, 0.8));

        gizmos.circle_2d(transform.translation.truncate(), 14.0, Color::srgb(1.0, 0.2, 0.2));
    }
}

pub fn ui_system(mut contexts: EguiContexts) {
    let ctx = contexts.ctx_mut();

    let transparent = egui::Frame::none()
        .fill(egui::Color32::TRANSPARENT)
        .inner_margin(16.0);

    egui::CentralPanel::default()
        .frame(transparent)
        .show(ctx, |ui| {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.heading("Bevy + egui");
                ui.label("The red dot is drawn by Bevy Gizmos.");
                ui.label("Everything outside this card is the Bevy viewport.");
                ui.separator();

                every_page_ever::MainPages::HomePage::view::show(ui);
            });
        });
}