use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
use emulation_gba_loader::{GbaCartridgeLoadMetadata, GbaProgramLoadReport};
use emulation_gba_machine::{GbaMachineBootPath, GbaMachineDisplayState, GbaMachineVisibleFrame};
use emulation_session_orchestrator::GbaLinkedSessionCompletedFramePublication;

use crate::headless_gba_keypad_text::format_pressed_keys_labels;
use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackReport;
use crate::headless_gba_linked_session_program_media_output_formatter::{
    format_final_machine_recent_hle_software_interrupt_fragment, format_final_machine_runtime_fragment, format_machine_cartridge_hardware_fragment,
};
use crate::headless_gba_linked_session_run_outcome::HeadlessGbaLinkedSessionLatestJoybusActivity;
use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunOutcome;

pub(crate) const GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_HORIZONTAL_PIXEL_COUNT;
pub(crate) const GBA_VISIBLE_SCANLINE_COUNT: usize = GbaMachineVisibleFrame::VISIBLE_SCANLINE_COUNT;

pub(crate) struct HeadlessGbaLinkedSessionFrameGridConsoleView {
    pub(crate) console_index: usize,
    pub(crate) frame_index: Option<u64>,
    pub(crate) captured_scanline_count: u16,
    pub(crate) rgba_bytes: Vec<u8>,
    pub(crate) boot_label: String,
    pub(crate) media_label: String,
    pub(crate) provenance_label: String,
    pub(crate) rom_path_label: String,
    pub(crate) display_label: String,
    pub(crate) display_status_label: String,
    pub(crate) runtime_label: String,
    pub(crate) recent_hle_label: String,
    pub(crate) pressed_keys_label: String,
    pub(crate) last_input_step_label: String,
    pub(crate) joybus_label: String,
    pub(crate) last_joybus_step_label: String,
    pub(crate) cartridge_hardware_label: String,
    pub(crate) save_writeback_label: String,
    pub(crate) last_save_writeback_step_label: String,
}

pub(crate) fn build_frame_grid_console_views(
    run_outcome: &HeadlessGbaLinkedSessionRunOutcome,
    writeback_reports: &[HeadlessGbaLinkedSessionCartridgeSaveWritebackReport],
) -> Vec<HeadlessGbaLinkedSessionFrameGridConsoleView> {
    let mut latest_publications_by_console_index: Vec<Option<&GbaLinkedSessionCompletedFramePublication>> = vec![None; run_outcome.attached_console_count()];
    for completed_frame_publication in run_outcome.completed_frame_publications() {
        let console_index = completed_frame_publication.console_index();
        if console_index < latest_publications_by_console_index.len() {
            latest_publications_by_console_index[console_index] = Some(completed_frame_publication);
        }
    }

    let final_machine_media_views = run_outcome.final_machine_media_views();

    (0..run_outcome.attached_console_count())
        .map(|console_index| {
            let latest_publication = latest_publications_by_console_index[console_index];
            let final_machine_media_view = final_machine_media_views.get(console_index).copied();

            let (boot_label, media_label, provenance_label, rom_path_label) = final_machine_media_view
                .map(build_media_labels)
                .unwrap_or_else(|| ("None".to_owned(), "No final media snapshot.".to_owned(), "none".to_owned(), "none".to_owned()));
            let (display_label, display_status_label) = final_machine_media_view
                .map(build_display_labels)
                .unwrap_or_else(|| ("none".to_owned(), "none".to_owned()));
            let runtime_label = final_machine_media_view
                .map(build_runtime_label)
                .unwrap_or_else(|| "none".to_owned());
            let recent_hle_label = final_machine_media_view
                .map(build_recent_hle_label)
                .unwrap_or_else(|| "none".to_owned());
            let (pressed_keys_label, last_input_step_label) = build_input_labels(run_outcome.last_applied_input_update(console_index));
            let (joybus_label, last_joybus_step_label) = build_joybus_labels(run_outcome.last_applied_joybus_activity(console_index));
            let cartridge_hardware_label = final_machine_media_view
                .map(build_cartridge_hardware_label)
                .unwrap_or_else(|| "none".to_owned());
            let (save_writeback_label, last_save_writeback_step_label) =
                build_save_writeback_labels(latest_writeback_report_for_console(writeback_reports, console_index));

            HeadlessGbaLinkedSessionFrameGridConsoleView {
                console_index,
                frame_index: latest_publication.map(|completed_frame_publication| completed_frame_publication.completed_frame().frame_index().0),
                captured_scanline_count: latest_publication.map_or(0, |completed_frame_publication| {
                    completed_frame_publication
                        .completed_frame()
                        .visible_frame()
                        .captured_scanline_count()
                }),
                rgba_bytes: latest_publication.map_or_else(build_blank_rgba_frame, |completed_frame_publication| {
                    visible_frame_to_rgba_bytes(completed_frame_publication.completed_frame().visible_frame())
                }),
                boot_label,
                media_label,
                provenance_label,
                rom_path_label,
                display_label,
                display_status_label,
                runtime_label,
                recent_hle_label,
                pressed_keys_label,
                last_input_step_label,
                joybus_label,
                last_joybus_step_label,
                cartridge_hardware_label,
                save_writeback_label,
                last_save_writeback_step_label,
            }
        })
        .collect()
}

fn build_media_labels(
    final_machine_media_view: crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionFinalMachineMediaView<'_>
) -> (String, String, String, String) {
    let Some(machine_load_report) = final_machine_media_view.machine_load_report() else {
        return (
            "None".to_owned(),
            "No cartridge or firmware loaded.".to_owned(),
            format_media_provenance_label(final_machine_media_view.machine_media_provenance()),
            format_rom_source_path_label(final_machine_media_view.cartridge_rom_source_path()),
        );
    };

    (
        format_boot_path(machine_load_report.boot_path()),
        format_media_label(machine_load_report),
        format_media_provenance_label(final_machine_media_view.machine_media_provenance()),
        format_rom_source_path_label(final_machine_media_view.cartridge_rom_source_path()),
    )
}

fn build_display_labels(
    final_machine_media_view: crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionFinalMachineMediaView<'_>
) -> (String, String) {
    let Some(machine_display_state) = final_machine_media_view.machine_display_state() else {
        return ("none".to_owned(), "none".to_owned());
    };

    (format_display_label(machine_display_state), format_display_status_label(machine_display_state))
}

fn build_cartridge_hardware_label(
    final_machine_media_view: crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionFinalMachineMediaView<'_>
) -> String {
    let formatted_fragment = format_machine_cartridge_hardware_fragment(final_machine_media_view.machine_cartridge_hardware_snapshot());
    if formatted_fragment.is_empty() {
        return "none".to_owned();
    }

    formatted_fragment.trim_start().to_owned()
}

fn build_runtime_label(
    final_machine_media_view: crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionFinalMachineMediaView<'_>
) -> String {
    let formatted_fragment = format_final_machine_runtime_fragment(final_machine_media_view.machine_runtime_state());
    if formatted_fragment.is_empty() {
        return "none".to_owned();
    }

    formatted_fragment.trim_start().to_owned()
}

fn build_recent_hle_label(
    final_machine_media_view: crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionFinalMachineMediaView<'_>
) -> String {
    let formatted_fragment =
        format_final_machine_recent_hle_software_interrupt_fragment(final_machine_media_view.machine_recent_hle_software_interrupt_state());
    if formatted_fragment.is_empty() {
        return "none".to_owned();
    }

    formatted_fragment
        .trim_start()
        .strip_prefix("hle=")
        .unwrap_or_else(|| formatted_fragment.trim_start())
        .to_owned()
}

fn format_boot_path(boot_path: GbaMachineBootPath) -> String {
    match boot_path {
        GbaMachineBootPath::Bios => "BIOS".to_owned(),
        GbaMachineBootPath::SkipBios => "Skip BIOS".to_owned(),
        GbaMachineBootPath::Multiboot => "Multiboot".to_owned(),
    }
}

fn format_media_label(machine_load_report: &GbaProgramLoadReport) -> String {
    if let Some(cartridge_metadata) = machine_load_report.cartridge_metadata() {
        return format_cartridge_label(cartridge_metadata);
    }

    if let Some(firmware_metadata) = machine_load_report.firmware_metadata() {
        return format!(
            "Firmware {:?} checksum 0x{:08X}",
            firmware_metadata.image_kind(),
            firmware_metadata.bios_checksum()
        );
    }

    "No cartridge".to_owned()
}

fn format_media_provenance_label(
    machine_media_provenance: Option<crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance>
) -> String {
    let Some(machine_media_provenance) = machine_media_provenance else {
        return "none".to_owned();
    };

    match machine_media_provenance {
        crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided => {
            "Owner provided".to_owned()
        }
        crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance::SynthesizedGameBoyPlayerJoybusBootstrap => {
            "Synthesized GBP JoyBus bootstrap".to_owned()
        }
        #[cfg(test)]
        crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance::DriverProvided => {
            "Driver provided".to_owned()
        }
    }
}

fn format_rom_source_path_label(cartridge_rom_source_path: Option<&str>) -> String {
    cartridge_rom_source_path.unwrap_or("none").to_owned()
}

fn format_display_label(machine_display_state: GbaMachineDisplayState) -> String {
    format!(
        "Mode {}, frame {}, {}",
        machine_display_state.display_mode(),
        if machine_display_state.frame_select() { 1 } else { 0 },
        if machine_display_state.forced_blank() { "forced blank" } else { "unblanked" }
    )
}

fn format_display_status_label(machine_display_state: GbaMachineDisplayState) -> String {
    format!(
        "VCOUNT {}, DISPSTAT 0x{:04X}, backdrop 0x{:04X}",
        machine_display_state.vertical_count(),
        machine_display_state.display_status_raw_value(),
        machine_display_state.backdrop_color_raw_value(),
    )
}

fn build_input_labels(
    latest_applied_input_update: Option<&crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate>
) -> (String, String) {
    let Some(latest_applied_input_update) = latest_applied_input_update else {
        return ("NONE".to_owned(), "none".to_owned());
    };

    (
        format_pressed_keys_labels(latest_applied_input_update.pressed_keys_mask()),
        latest_applied_input_update.session_step_index().to_string(),
    )
}

fn build_joybus_labels(latest_joybus_activity: Option<HeadlessGbaLinkedSessionLatestJoybusActivity<'_>>) -> (String, String) {
    let Some(latest_joybus_activity) = latest_joybus_activity else {
        return ("none".to_owned(), "none".to_owned());
    };

    (
        format_latest_joybus_activity(latest_joybus_activity),
        latest_joybus_activity.session_step_index().to_string(),
    )
}

fn latest_writeback_report_for_console<'a>(
    writeback_reports: &'a [HeadlessGbaLinkedSessionCartridgeSaveWritebackReport],
    console_index: usize,
) -> Option<&'a HeadlessGbaLinkedSessionCartridgeSaveWritebackReport> {
    writeback_reports
        .iter()
        .filter(|writeback_report| writeback_report.console_index() == console_index)
        .max_by_key(|writeback_report| {
            (
                writeback_report.session_step_index().unwrap_or(usize::MAX),
                writeback_report.session_step_index().is_none(),
            )
        })
}

fn build_save_writeback_labels(latest_writeback_report: Option<&HeadlessGbaLinkedSessionCartridgeSaveWritebackReport>) -> (String, String) {
    let Some(latest_writeback_report) = latest_writeback_report else {
        return ("none".to_owned(), "none".to_owned());
    };

    (
        format!(
            "{} bytes -> {}",
            latest_writeback_report.written_byte_count(),
            latest_writeback_report.output_file_path()
        ),
        latest_writeback_report
            .session_step_index()
            .map_or_else(|| "final".to_owned(), |session_step_index| session_step_index.to_string()),
    )
}

fn format_latest_joybus_activity(latest_joybus_activity: HeadlessGbaLinkedSessionLatestJoybusActivity<'_>) -> String {
    match latest_joybus_activity {
        HeadlessGbaLinkedSessionLatestJoybusActivity::Mode(applied_joybus_mode_update) => format!(
            "Mode ctl=0x{:04X} sts=0x{:04X}",
            applied_joybus_mode_update.joybus_control(),
            applied_joybus_mode_update.joybus_status(),
        ),
        HeadlessGbaLinkedSessionLatestJoybusActivity::HostTransfer(applied_joybus_host_transfer_update) => format!(
            "Host xfer tx=0x{:08X} ctl=0x{:04X} sts=0x{:04X}",
            applied_joybus_host_transfer_update.joybus_transmit_data(),
            applied_joybus_host_transfer_update.joybus_control(),
            applied_joybus_host_transfer_update.joybus_status(),
        ),
        HeadlessGbaLinkedSessionLatestJoybusActivity::Packet(applied_joybus_packet_update) => format!(
            "{} -> {}",
            format_game_boy_player_joybus_command(applied_joybus_packet_update.command()),
            format_game_boy_player_joybus_response(applied_joybus_packet_update.response()),
        ),
    }
}

fn format_game_boy_player_joybus_command(command: GbaGameBoyPlayerJoybusCommand) -> String {
    match command {
        GbaGameBoyPlayerJoybusCommand::Poll => "Poll".to_owned(),
        GbaGameBoyPlayerJoybusCommand::Reset => "Reset".to_owned(),
        GbaGameBoyPlayerJoybusCommand::Receive { received_data } => format!("Receive(0x{received_data:08X})"),
        GbaGameBoyPlayerJoybusCommand::Transfer => "Transfer".to_owned(),
    }
}

fn format_game_boy_player_joybus_response(response: GbaGameBoyPlayerJoybusResponse) -> String {
    match response {
        GbaGameBoyPlayerJoybusResponse::Status { status } => format!("Status(0x{status:02X})"),
        GbaGameBoyPlayerJoybusResponse::ReceiveStatus { status } => format!("ReceiveStatus(0x{status:02X})"),
        GbaGameBoyPlayerJoybusResponse::TransferData { transmit_data, status } => {
            format!("TransferData(0x{transmit_data:08X},0x{status:02X})")
        }
    }
}

fn format_cartridge_label(cartridge_metadata: &GbaCartridgeLoadMetadata) -> String {
    let header = cartridge_metadata.header();
    let game_title = header.game_title_text();
    let game_code = header.game_code_text();

    if game_title.is_empty() {
        return format!(
            "Cartridge {} ({} bytes visible)",
            if game_code.is_empty() { "unknown".to_owned() } else { game_code },
            cartridge_metadata.visible_rom_byte_count()
        );
    }

    format!(
        "{} ({}, {} bytes visible)",
        game_title,
        if game_code.is_empty() { "no code".to_owned() } else { game_code },
        cartridge_metadata.visible_rom_byte_count()
    )
}

fn build_blank_rgba_frame() -> Vec<u8> {
    let mut rgba_bytes = vec![0u8; GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT * GBA_VISIBLE_SCANLINE_COUNT * 4];

    for alpha_index in (3..rgba_bytes.len()).step_by(4) {
        rgba_bytes[alpha_index] = 0xFF;
    }

    rgba_bytes
}

fn visible_frame_to_rgba_bytes(visible_frame: &GbaMachineVisibleFrame) -> Vec<u8> {
    let mut rgba_bytes = build_blank_rgba_frame();

    for scanline in 0..GBA_VISIBLE_SCANLINE_COUNT as u16 {
        let Some(scanline_colors) = visible_frame.scanline_colors(scanline) else {
            continue;
        };

        for (pixel_index, color) in scanline_colors.iter().enumerate() {
            let rgba_start_index = ((scanline as usize * GBA_VISIBLE_HORIZONTAL_PIXEL_COUNT) + pixel_index) * 4;
            rgba_bytes[rgba_start_index] = gba_color_component_to_u8(color.red());
            rgba_bytes[rgba_start_index + 1] = gba_color_component_to_u8(color.green());
            rgba_bytes[rgba_start_index + 2] = gba_color_component_to_u8(color.blue());
        }
    }

    rgba_bytes
}

fn gba_color_component_to_u8(color_component: u8) -> u8 {
    (color_component << 3) | (color_component >> 2)
}
