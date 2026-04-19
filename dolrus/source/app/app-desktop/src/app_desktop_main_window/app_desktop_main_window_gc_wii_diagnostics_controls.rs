use eframe::egui::{self, CornerRadius, Frame, Margin, RichText, Stroke};

use super::AppDesktopMainWindowState;
use super::app_desktop_main_window_gc_wii_diagnostics_selection::{format_gc_wii_capture_address_range, format_gc_wii_capture_limit};
use super::app_desktop_main_window_workspace_theme::AppDesktopWorkspaceTheme;
use super::app_desktop_main_window_workspace_widgets::draw_workspace_action_button;

impl AppDesktopMainWindowState {
    pub(crate) fn show_gc_wii_diagnostics_advanced_controls(
        &mut self,
        user_interface: &mut egui::Ui,
        background_task_in_progress: bool,
        workspace_theme: AppDesktopWorkspaceTheme,
    ) {
        user_interface.add_space(8.0);
        self.show_gc_wii_apploader_callback_budget_control(user_interface, background_task_in_progress, workspace_theme);
        user_interface.add_space(8.0);
        self.show_gc_wii_main_dol_trace_budget_control(user_interface, background_task_in_progress, workspace_theme);
        user_interface.add_space(8.0);
        self.show_gc_wii_main_dol_instruction_budget_control(user_interface, background_task_in_progress, workspace_theme);
        user_interface.add_space(8.0);
        self.show_gc_wii_main_dol_memory_capture_limits_control(user_interface, background_task_in_progress, workspace_theme);
        user_interface.add_space(8.0);
        self.show_gc_wii_main_dol_capture_address_range_control(user_interface, background_task_in_progress, workspace_theme);
    }

    fn show_gc_wii_apploader_callback_budget_control(
        &mut self,
        user_interface: &mut egui::Ui,
        background_task_in_progress: bool,
        workspace_theme: AppDesktopWorkspaceTheme,
    ) {
        Frame::new()
            .fill(workspace_theme.background_panel)
            .stroke(Stroke::new(1.0, workspace_theme.background_control_secondary_dark))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::same(8))
            .show(user_interface, |user_interface| {
                user_interface.horizontal(|user_interface| {
                    user_interface.label(
                        RichText::new("Apploader Callback Budget")
                            .strong()
                            .color(workspace_theme.foreground),
                    );
                    user_interface.add_space(user_interface.available_width());
                    user_interface.label(
                        RichText::new(format!(
                            "{} instructions",
                            self.gc_wii_diagnostics_selection.maximum_apploader_callback_instruction_count()
                        ))
                        .color(workspace_theme.foreground),
                    );
                });
                user_interface.add_space(6.0);
                user_interface.label(
                    RichText::new(
                        "Controls the per-callback instruction budget used while the bundled diagnostics run boots through the apploader before the main-DOL handoff.",
                    )
                    .color(workspace_theme.foreground_preview),
                );
                user_interface.add_space(6.0);
                user_interface.horizontal(|user_interface| {
                    user_interface.label(RichText::new("Instruction count").color(workspace_theme.foreground));
                    let mut maximum_apploader_callback_instruction_count =
                        self.gc_wii_diagnostics_selection.maximum_apploader_callback_instruction_count();
                    let response = user_interface.add_enabled(
                        !background_task_in_progress,
                        egui::DragValue::new(&mut maximum_apploader_callback_instruction_count)
                            .range(0..=u64::MAX)
                            .speed(1.0),
                    );
                    if response.changed() {
                        self.set_gc_wii_maximum_apploader_callback_instruction_count(maximum_apploader_callback_instruction_count);
                    }
                });
            });
    }

    fn show_gc_wii_main_dol_trace_budget_control(
        &mut self,
        user_interface: &mut egui::Ui,
        background_task_in_progress: bool,
        workspace_theme: AppDesktopWorkspaceTheme,
    ) {
        Frame::new()
            .fill(workspace_theme.background_panel)
            .stroke(Stroke::new(1.0, workspace_theme.background_control_secondary_dark))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::same(8))
            .show(user_interface, |user_interface| {
                user_interface.horizontal(|user_interface| {
                    user_interface.label(
                        RichText::new("Main-DOL Trace Budget")
                            .strong()
                            .color(workspace_theme.foreground),
                    );
                    user_interface.add_space(user_interface.available_width());
                    user_interface.label(
                        RichText::new(format!(
                            "{} instructions",
                            self.gc_wii_diagnostics_selection.main_dol_trace_instruction_count()
                        ))
                        .color(workspace_theme.foreground),
                    );
                });
                user_interface.add_space(6.0);
                user_interface.label(
                    RichText::new(
                        "Controls how many main-DOL instructions are recorded into the trace artifact after the apploader handoff. Zero leaves trace capture disabled.",
                    )
                    .color(workspace_theme.foreground_preview),
                );
                user_interface.add_space(6.0);
                user_interface.horizontal(|user_interface| {
                    user_interface.label(RichText::new("Trace instructions").color(workspace_theme.foreground));
                    let mut main_dol_trace_instruction_count = self.gc_wii_diagnostics_selection.main_dol_trace_instruction_count();
                    let response = user_interface.add_enabled(
                        !background_task_in_progress,
                        egui::DragValue::new(&mut main_dol_trace_instruction_count)
                            .range(0..=u64::MAX)
                            .speed(1.0),
                    );
                    if response.changed() {
                        self.set_gc_wii_main_dol_trace_instruction_count(main_dol_trace_instruction_count);
                    }
                });
            });
    }

    fn show_gc_wii_main_dol_instruction_budget_control(
        &mut self,
        user_interface: &mut egui::Ui,
        background_task_in_progress: bool,
        workspace_theme: AppDesktopWorkspaceTheme,
    ) {
        Frame::new()
            .fill(workspace_theme.background_panel)
            .stroke(Stroke::new(1.0, workspace_theme.background_control_secondary_dark))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::same(8))
            .show(user_interface, |user_interface| {
                user_interface.horizontal(|user_interface| {
                    user_interface.label(
                        RichText::new("Main-DOL Instruction Budget")
                            .strong()
                            .color(workspace_theme.foreground),
                    );
                    user_interface.add_space(user_interface.available_width());
                    user_interface.label(
                        RichText::new(format!("{} instructions", self.gc_wii_diagnostics_selection.main_dol_instruction_count()))
                            .color(workspace_theme.foreground),
                    );
                });
                user_interface.add_space(6.0);
                user_interface.label(
                    RichText::new("Controls how many main-DOL instructions the bundled diagnostics run executes after the apploader handoff.")
                        .color(workspace_theme.foreground_preview),
                );
                user_interface.add_space(6.0);
                user_interface.horizontal(|user_interface| {
                    user_interface.label(RichText::new("Instruction count").color(workspace_theme.foreground));
                    let mut main_dol_instruction_count = self.gc_wii_diagnostics_selection.main_dol_instruction_count();
                    let response = user_interface.add_enabled(
                        !background_task_in_progress,
                        egui::DragValue::new(&mut main_dol_instruction_count)
                            .range(1..=u64::MAX)
                            .speed(1.0),
                    );
                    if response.changed() {
                        self.set_gc_wii_main_dol_instruction_count(main_dol_instruction_count);
                    }
                });
            });
    }

    fn show_gc_wii_main_dol_memory_capture_limits_control(
        &mut self,
        user_interface: &mut egui::Ui,
        background_task_in_progress: bool,
        workspace_theme: AppDesktopWorkspaceTheme,
    ) {
        Frame::new()
            .fill(workspace_theme.background_panel)
            .stroke(Stroke::new(1.0, workspace_theme.background_control_secondary_dark))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::same(8))
            .show(user_interface, |user_interface| {
                user_interface.horizontal(|user_interface| {
                    user_interface.label(
                        RichText::new("Main-DOL Memory Capture Limits")
                            .strong()
                            .color(workspace_theme.foreground),
                    );
                    user_interface.add_space(user_interface.available_width());
                    user_interface.label(
                        RichText::new(format!(
                            "reads={} writes={}",
                            format_gc_wii_capture_limit(self.gc_wii_diagnostics_selection.main_dol_read_capture_limit()),
                            format_gc_wii_capture_limit(self.gc_wii_diagnostics_selection.main_dol_write_capture_limit()),
                        ))
                        .color(workspace_theme.foreground),
                    );
                });
                user_interface.add_space(6.0);
                user_interface.label(
                    RichText::new("Controls how many main-DOL memory reads and writes are captured in the diagnostics bundle. Zero keeps capture unlimited.")
                        .color(workspace_theme.foreground_preview),
                );
                user_interface.add_space(6.0);
                user_interface.horizontal(|user_interface| {
                    user_interface.label(RichText::new("Read limit").color(workspace_theme.foreground));
                    let mut main_dol_read_capture_limit = self.gc_wii_diagnostics_selection.main_dol_read_capture_limit();
                    let read_limit_response = user_interface.add_enabled(
                        !background_task_in_progress,
                        egui::DragValue::new(&mut main_dol_read_capture_limit)
                            .range(0..=u64::MAX)
                            .speed(1.0),
                    );
                    if read_limit_response.changed() {
                        self.set_gc_wii_main_dol_read_capture_limit(main_dol_read_capture_limit);
                    }

                    user_interface.add_space(12.0);
                    user_interface.label(RichText::new("Write limit").color(workspace_theme.foreground));
                    let mut main_dol_write_capture_limit = self.gc_wii_diagnostics_selection.main_dol_write_capture_limit();
                    let write_limit_response = user_interface.add_enabled(
                        !background_task_in_progress,
                        egui::DragValue::new(&mut main_dol_write_capture_limit)
                            .range(0..=u64::MAX)
                            .speed(1.0),
                    );
                    if write_limit_response.changed() {
                        self.set_gc_wii_main_dol_write_capture_limit(main_dol_write_capture_limit);
                    }
                });
            });
    }

    fn show_gc_wii_main_dol_capture_address_range_control(
        &mut self,
        user_interface: &mut egui::Ui,
        background_task_in_progress: bool,
        workspace_theme: AppDesktopWorkspaceTheme,
    ) {
        Frame::new()
            .fill(workspace_theme.background_panel)
            .stroke(Stroke::new(1.0, workspace_theme.background_control_secondary_dark))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::same(8))
            .show(user_interface, |user_interface| {
                user_interface.horizontal(|user_interface| {
                    user_interface.label(
                        RichText::new("Main-DOL Capture Address Range")
                            .strong()
                            .color(workspace_theme.foreground),
                    );
                    user_interface.add_space(user_interface.available_width());
                    user_interface.label(
                        RichText::new(format_gc_wii_capture_address_range(
                            self.gc_wii_diagnostics_selection.main_dol_capture_address_range(),
                        ))
                        .color(workspace_theme.foreground),
                    );
                });
                user_interface.add_space(6.0);
                user_interface.label(
                    RichText::new(
                        "Optionally restricts captured main-DOL memory accesses to a half-open address window. Disable it to keep read and write capture global.",
                    )
                    .color(workspace_theme.foreground_preview),
                );
                user_interface.add_space(6.0);
                let capture_address_range_enabled = self.gc_wii_diagnostics_selection.main_dol_capture_address_range().is_some();
                let toggle_label = if capture_address_range_enabled {
                    "Disable Range"
                } else {
                    "Enable Range"
                };
                if draw_workspace_action_button(
                    user_interface,
                    toggle_label,
                    !background_task_in_progress,
                    capture_address_range_enabled,
                )
                .clicked()
                {
                    if capture_address_range_enabled {
                        self.disable_gc_wii_main_dol_capture_address_range();
                    } else {
                        self.enable_gc_wii_main_dol_capture_address_range();
                    }
                }

                if let Some((start_address, end_address_exclusive)) = self.gc_wii_diagnostics_selection.main_dol_capture_address_range() {
                    user_interface.add_space(6.0);
                    user_interface.horizontal(|user_interface| {
                        user_interface.label(RichText::new("Start").color(workspace_theme.foreground));
                        let mut current_start_address = start_address;
                        let start_response = user_interface.add_enabled(
                            !background_task_in_progress,
                            egui::DragValue::new(&mut current_start_address)
                                .range(0..=u32::MAX - 1)
                                .speed(1.0)
                                .hexadecimal(8, false, true),
                        );
                        if start_response.changed() {
                            self.set_gc_wii_main_dol_capture_address_range_start(current_start_address);
                        }

                        user_interface.add_space(12.0);
                        user_interface.label(RichText::new("End (exclusive)").color(workspace_theme.foreground));
                        let mut current_end_address_exclusive = end_address_exclusive;
                        let end_response = user_interface.add_enabled(
                            !background_task_in_progress,
                            egui::DragValue::new(&mut current_end_address_exclusive)
                                .range(1..=u32::MAX)
                                .speed(1.0)
                                .hexadecimal(8, false, true),
                        );
                        if end_response.changed() {
                            self.set_gc_wii_main_dol_capture_address_range_end_exclusive(current_end_address_exclusive);
                        }
                    });
                }
            });
    }
}
