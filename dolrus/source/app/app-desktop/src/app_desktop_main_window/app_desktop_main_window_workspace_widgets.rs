use eframe::egui::{self, Align, CornerRadius, Frame, Layout, Margin, Response, RichText, Sense, Stroke, StrokeKind, UiBuilder, Vec2, vec2};

use super::app_desktop_main_window_workspace_theme::AppDesktopWorkspaceTheme;

#[derive(Clone, Copy)]
pub(crate) struct WorkspaceActionButton<'a> {
    pub(crate) label: &'a str,
    pub(crate) enabled: bool,
    pub(crate) emphasized: bool,
}

impl<'a> WorkspaceActionButton<'a> {
    pub(crate) fn new(
        label: &'a str,
        enabled: bool,
        emphasized: bool,
    ) -> Self {
        Self { label, enabled, emphasized }
    }
}

pub(crate) struct WorkspaceDetailRowResponse {
    clicked_buttons: Vec<String>,
}

impl WorkspaceDetailRowResponse {
    pub(crate) fn button_clicked(
        &self,
        label: &str,
    ) -> bool {
        self.clicked_buttons
            .iter()
            .any(|clicked_button| clicked_button == label)
    }
}

pub(crate) fn show_workspace_section_header(
    user_interface: &mut egui::Ui,
    title: &str,
    subtitle: &str,
) {
    let workspace_theme = AppDesktopWorkspaceTheme::default();
    Frame::new()
        .fill(workspace_theme.background_primary)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin::same(8))
        .show(user_interface, |user_interface| {
            user_interface.label(RichText::new(title).strong().color(workspace_theme.foreground));
            user_interface.label(RichText::new(subtitle).color(workspace_theme.foreground_preview));
        });
}

pub(crate) fn draw_workspace_action_button(
    user_interface: &mut egui::Ui,
    label: &str,
    enabled: bool,
    emphasized: bool,
) -> Response {
    let workspace_theme = AppDesktopWorkspaceTheme::default();
    let text_color = if enabled {
        workspace_theme.foreground
    } else {
        workspace_theme.foreground_preview
    };
    let font_id = egui::TextStyle::Button.resolve(user_interface.style());
    let galley = user_interface
        .ctx()
        .fonts(|fonts| fonts.layout_no_wrap(label.to_owned(), font_id.clone(), text_color));
    let desired_size = vec2(galley.size().x + 20.0, 28.0);
    let fill = if emphasized {
        workspace_theme.background_control_primary
    } else {
        workspace_theme.background_panel
    };
    let border_color = if emphasized {
        workspace_theme.background_control_primary_dark
    } else {
        workspace_theme.background_control_secondary_dark
    };
    let button = egui::Button::new(RichText::new(label).color(text_color))
        .min_size(desired_size)
        .fill(fill)
        .stroke(Stroke::new(1.0, border_color))
        .corner_radius(CornerRadius::same(6));
    let response = user_interface.add_enabled(enabled, button);

    if enabled {
        if response.is_pointer_button_down_on() {
            user_interface
                .painter()
                .rect_filled(response.rect, CornerRadius::same(6), workspace_theme.pressed_tint);
        } else if response.hovered() {
            user_interface
                .painter()
                .rect_filled(response.rect, CornerRadius::same(6), workspace_theme.hover_tint);
        }
    }

    if response.has_focus() {
        user_interface.painter().rect_stroke(
            response.rect,
            CornerRadius::same(6),
            Stroke::new(1.0, workspace_theme.selected_border),
            StrokeKind::Inside,
        );
    }

    response
}

pub(crate) fn draw_workspace_detail_row(
    user_interface: &mut egui::Ui,
    title: &str,
    primary_detail: &str,
    secondary_detail: Option<&str>,
    trailing_text: &str,
    selected: bool,
    is_ok: bool,
    actions: &[WorkspaceActionButton<'_>],
) -> WorkspaceDetailRowResponse {
    let workspace_theme = AppDesktopWorkspaceTheme::default();
    let row_height = if secondary_detail.is_some() { 92.0 } else { 72.0 };
    let (rect, response) = user_interface.allocate_exact_size(vec2(user_interface.available_width(), row_height), Sense::hover());

    let fill = if selected {
        workspace_theme.selected_background
    } else if response.hovered() {
        workspace_theme.background_control_secondary_dark
    } else {
        workspace_theme.background_panel
    };
    user_interface
        .painter()
        .rect_filled(rect, CornerRadius::ZERO, fill);
    user_interface.painter().rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(
            1.0,
            if selected {
                workspace_theme.selected_border
            } else {
                workspace_theme.background_control_secondary_dark
            },
        ),
        StrokeKind::Inside,
    );

    let inner_rect = rect.shrink2(vec2(8.0, 8.0));
    let mut inner_user_interface = user_interface.new_child(
        UiBuilder::new()
            .max_rect(inner_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    inner_user_interface.set_clip_rect(inner_rect);

    let mut clicked_buttons = Vec::new();
    inner_user_interface.horizontal(|user_interface| {
        user_interface.vertical(|user_interface| {
            user_interface.label(RichText::new(title).strong().color(workspace_theme.foreground));
            user_interface.label(RichText::new(trailing_text).color(if is_ok { workspace_theme.foreground } else { workspace_theme.danger }));
        });
        user_interface.add_space(user_interface.available_width());
        user_interface.with_layout(Layout::right_to_left(Align::Center), |user_interface| {
            for action in actions.iter().rev() {
                if draw_workspace_action_button(user_interface, action.label, action.enabled, action.emphasized).clicked() {
                    clicked_buttons.push(action.label.to_owned());
                }
            }
        });
    });

    inner_user_interface.add_space(6.0);
    inner_user_interface.label(RichText::new(primary_detail).color(workspace_theme.foreground));
    if let Some(secondary_detail) = secondary_detail {
        inner_user_interface.add_space(2.0);
        inner_user_interface.label(RichText::new(secondary_detail).color(workspace_theme.foreground));
    }

    WorkspaceDetailRowResponse { clicked_buttons }
}

pub(crate) fn draw_workspace_list_row(
    user_interface: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    trailing_text: &str,
    selected: bool,
    is_ok: bool,
) -> Response {
    let workspace_theme = AppDesktopWorkspaceTheme::default();
    let row_height = 54.0;
    let (rect, response) = user_interface.allocate_exact_size(vec2(user_interface.available_width(), row_height), Sense::click());
    if selected {
        user_interface
            .painter()
            .rect_filled(rect, CornerRadius::ZERO, workspace_theme.selected_background);
        user_interface
            .painter()
            .rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, workspace_theme.selected_border), StrokeKind::Inside);
    } else if response.is_pointer_button_down_on() {
        user_interface
            .painter()
            .rect_filled(rect, CornerRadius::ZERO, workspace_theme.pressed_tint);
    } else if response.hovered() {
        user_interface
            .painter()
            .rect_filled(rect, CornerRadius::ZERO, workspace_theme.hover_tint);
    }

    let inner_rect = rect.shrink2(vec2(8.0, 6.0));
    let mut inner_user_interface = user_interface.new_child(
        UiBuilder::new()
            .max_rect(inner_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    inner_user_interface.set_clip_rect(inner_rect);

    inner_user_interface.vertical(|user_interface| {
        user_interface.label(RichText::new(title).strong().color(workspace_theme.foreground));
        if !subtitle.is_empty() {
            user_interface.label(RichText::new(subtitle).color(workspace_theme.foreground));
        }
    });

    inner_user_interface.with_layout(egui::Layout::right_to_left(egui::Align::Center), |user_interface| {
        user_interface.label(RichText::new(trailing_text).color(if is_ok { workspace_theme.foreground } else { workspace_theme.danger }));
    });

    response
}

pub(crate) fn fit_bitmap_into_available_space(
    available_size: Vec2,
    bitmap_width: usize,
    bitmap_height: usize,
) -> Vec2 {
    let width_scale = available_size.x / bitmap_width as f32;
    let height_scale = available_size.y / bitmap_height as f32;
    let scale = width_scale.min(height_scale).max(1.0);

    Vec2::new(bitmap_width as f32 * scale, bitmap_height as f32 * scale)
}
