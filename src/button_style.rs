//! One button style for the whole UI (Sayyid: 所有按钮一个风格).
//! Every action button — accent, soft, disabled, Android-version
//! download/switch, lab, settings — uses these exact metrics.
//! Toggle switches and segmented controls are the deliberate
//! pill exception (see BOX_RADIUS note in main.rs).
pub const HEIGHT: f32 = 38.0;
pub const FONT_SIZE: f32 = 13.5;
pub const FONT_MIN: f32 = 11.0;
/// Horizontal padding on each side of the label.
pub const PAD_X: f32 = 18.0;
pub const MIN_WIDTH: f32 = 80.0;
pub const RADIUS: f32 = 14.0;
/// Fixed width for value pills (memory/cores/port/geo DragValue)
/// so 4096 MB and 4核 pills are exactly the same size.
pub const VALUE_WIDTH: f32 = 128.0;

/// One progress bar for the whole UI. egui::ProgressBar paints
/// its fill with visuals.selection.bg_fill, which is a 22%-alpha
/// accent wash for text selection — on a white card that made a
/// 6% download bar pale yellow and nearly invisible. This paints
/// an opaque accent fill on a clearly outlined track instead:
/// 16 high, radius 8, 1.5px strong border, % text centred.
pub const PROGRESS_HEIGHT: f32 = 16.0;
pub fn progress_bar(
    ui: &mut egui::Ui,
    fraction: f32,
    fill: egui::Color32,
    track: egui::Color32,
    border: egui::Color32,
    text: egui::Color32,
) -> egui::Response {
    let fraction = fraction.clamp(0.0, 1.0);
    let width = ui.available_width().max(40.0);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, PROGRESS_HEIGHT), egui::Sense::hover());
    let radius = egui::CornerRadius::same((PROGRESS_HEIGHT / 2.0) as u8);
    ui.painter().rect(
        rect,
        radius,
        track,
        egui::Stroke::new(1.5_f32, border),
        egui::StrokeKind::Inside,
    );
    if fraction > 0.0 {
        // Keep even 1% visible as a solid accent nub.
        let fill_w = (rect.width() * fraction).max(PROGRESS_HEIGHT).min(rect.width());
        let fill_rect = egui::Rect::from_min_size(rect.min, egui::vec2(fill_w, rect.height()));
        ui.painter().rect_filled(fill_rect, radius, fill);
    }
    let pct = (fraction * 100.0).round() as u32;
    // White once the fill reaches the centred label, else theme text.
    let label_color = if fraction >= 0.45 { egui::Color32::WHITE } else { text };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("{pct}%"),
        egui::FontId::proportional(12.0),
        label_color,
    );
    response
}
