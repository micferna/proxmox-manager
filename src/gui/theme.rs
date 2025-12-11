use egui::{Color32, FontFamily, FontId, Rounding, Stroke, Style, TextStyle, Visuals};

/// Proxmox-inspired dark theme colors
pub struct Colors;

impl Colors {
    // Background colors
    pub const BG_DARK: Color32 = Color32::from_rgb(30, 30, 36);
    pub const BG_MEDIUM: Color32 = Color32::from_rgb(40, 42, 48);
    pub const BG_LIGHT: Color32 = Color32::from_rgb(50, 52, 58);
    pub const BG_HOVER: Color32 = Color32::from_rgb(60, 62, 70);

    // Accent colors (Proxmox orange)
    pub const ACCENT: Color32 = Color32::from_rgb(229, 109, 0);
    pub const ACCENT_LIGHT: Color32 = Color32::from_rgb(255, 140, 50);
    pub const ACCENT_DARK: Color32 = Color32::from_rgb(180, 85, 0);

    // Text colors
    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(240, 240, 245);
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(160, 165, 175);
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(100, 105, 115);

    // Status colors
    pub const SUCCESS: Color32 = Color32::from_rgb(76, 175, 80);
    pub const WARNING: Color32 = Color32::from_rgb(255, 193, 7);
    pub const ERROR: Color32 = Color32::from_rgb(244, 67, 54);
    pub const INFO: Color32 = Color32::from_rgb(33, 150, 243);

    // VM Status colors
    pub const VM_RUNNING: Color32 = Color32::from_rgb(76, 175, 80);
    pub const VM_STOPPED: Color32 = Color32::from_rgb(158, 158, 158);
    pub const VM_PAUSED: Color32 = Color32::from_rgb(255, 193, 7);
    pub const VM_TEMPLATE: Color32 = Color32::from_rgb(33, 150, 243);

    // Border
    pub const BORDER: Color32 = Color32::from_rgb(70, 72, 80);
    pub const BORDER_LIGHT: Color32 = Color32::from_rgb(90, 92, 100);
}

/// Setup custom dark theme style
pub fn setup_custom_style(ctx: &egui::Context) {
    let mut style = Style::default();

    // Dark visuals
    let mut visuals = Visuals::dark();

    // Window
    visuals.window_fill = Colors::BG_MEDIUM;
    visuals.window_stroke = Stroke::new(1.0, Colors::BORDER);
    visuals.window_rounding = Rounding::same(8.0);

    // Panel
    visuals.panel_fill = Colors::BG_DARK;

    // Widgets
    visuals.widgets.noninteractive.bg_fill = Colors::BG_LIGHT;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Colors::TEXT_SECONDARY);
    visuals.widgets.noninteractive.rounding = Rounding::same(4.0);

    visuals.widgets.inactive.bg_fill = Colors::BG_LIGHT;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, Colors::TEXT_PRIMARY);
    visuals.widgets.inactive.rounding = Rounding::same(4.0);

    visuals.widgets.hovered.bg_fill = Colors::BG_HOVER;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, Colors::TEXT_PRIMARY);
    visuals.widgets.hovered.rounding = Rounding::same(4.0);

    visuals.widgets.active.bg_fill = Colors::ACCENT_DARK;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Colors::TEXT_PRIMARY);
    visuals.widgets.active.rounding = Rounding::same(4.0);

    visuals.widgets.open.bg_fill = Colors::BG_HOVER;
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, Colors::TEXT_PRIMARY);

    // Selection
    visuals.selection.bg_fill = Colors::ACCENT.linear_multiply(0.3);
    visuals.selection.stroke = Stroke::new(1.0, Colors::ACCENT);

    // Hyperlinks
    visuals.hyperlink_color = Colors::ACCENT_LIGHT;

    // Extreme background
    visuals.extreme_bg_color = Colors::BG_DARK;
    visuals.faint_bg_color = Colors::BG_LIGHT;

    // Striped table
    visuals.striped = true;

    style.visuals = visuals;

    // Text styles
    style.text_styles = [
        (TextStyle::Heading, FontId::new(24.0, FontFamily::Proportional)),
        (TextStyle::Name("heading2".into()), FontId::new(20.0, FontFamily::Proportional)),
        (TextStyle::Name("heading3".into()), FontId::new(16.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
        (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
    ]
    .into();

    // Spacing
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.window_margin = egui::Margin::same(12.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.indent = 20.0;

    ctx.set_style(style);
}

/// Status indicator widget
pub fn status_dot(ui: &mut egui::Ui, color: Color32, tooltip: &str) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());

    if ui.is_rect_visible(rect) {
        ui.painter().circle_filled(rect.center(), 5.0, color);
    }

    if !tooltip.is_empty() {
        response.on_hover_text(tooltip);
    }
}

/// Styled button
pub fn accent_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let button = egui::Button::new(
        egui::RichText::new(text).color(Colors::TEXT_PRIMARY)
    )
    .fill(Colors::ACCENT)
    .rounding(Rounding::same(4.0));

    ui.add(button)
}

/// Danger button (red)
pub fn danger_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let button = egui::Button::new(
        egui::RichText::new(text).color(Colors::TEXT_PRIMARY)
    )
    .fill(Colors::ERROR)
    .rounding(Rounding::same(4.0));

    ui.add(button)
}

/// Success button (green)
pub fn success_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let button = egui::Button::new(
        egui::RichText::new(text).color(Colors::TEXT_PRIMARY)
    )
    .fill(Colors::SUCCESS)
    .rounding(Rounding::same(4.0));

    ui.add(button)
}

/// Section header
pub fn section_header(ui: &mut egui::Ui, title: &str) {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.add(egui::Label::new(
            egui::RichText::new(title)
                .color(Colors::TEXT_PRIMARY)
                .strong()
                .size(16.0)
        ));
        ui.add_space(8.0);
        ui.add(egui::Separator::default().horizontal());
    });
    ui.add_space(4.0);
}

/// Card-style frame
pub fn card_frame(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(Colors::BG_MEDIUM)
        .rounding(Rounding::same(8.0))
        .stroke(Stroke::new(1.0, Colors::BORDER))
        .inner_margin(egui::Margin::same(12.0))
        .show(ui, add_contents);
}

/// Sidebar item
pub fn sidebar_item(ui: &mut egui::Ui, icon: &str, label: &str, selected: bool) -> egui::Response {
    let fill = if selected { Colors::ACCENT.linear_multiply(0.3) } else { Color32::TRANSPARENT };
    let text_color = if selected { Colors::ACCENT_LIGHT } else { Colors::TEXT_PRIMARY };

    let button = egui::Button::new(
        egui::RichText::new(format!("{} {}", icon, label))
            .color(text_color)
    )
    .fill(fill)
    .stroke(Stroke::NONE)
    .rounding(Rounding::same(4.0))
    .min_size(egui::vec2(180.0, 32.0));

    ui.add(button)
}
