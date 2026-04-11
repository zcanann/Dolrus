use emulation_gba_loader::{GbaCartridgeHardwareFeature, GbaCartridgeLoadMetadata, GbaFirmwareLoadMetadata, GbaProgramLoadReport};
use emulation_gba_machine::{
    GbaCartridgeEepromCommandState, GbaCartridgeEepromState, GbaMachineDisplayState, GbaMachineLowPowerState, GbaMachineRecentHleSoftwareInterruptState,
    GbaMachineRuntimeState,
};
use emulation_session_types::SessionId;

use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackReport;
use crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot;
use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;
use crate::headless_gba_linked_session_runner::{
    HeadlessGbaLinkedSessionAppliedProgramClearUpdate, HeadlessGbaLinkedSessionAppliedProgramLoadUpdate, HeadlessGbaLinkedSessionAppliedProgramUpdate,
    HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate, HeadlessGbaLinkedSessionFinalMachineMediaView,
};

const GBA_RTC_CONTROL_HOUR24_BIT: u8 = 0x40;
const GBA_RTC_HOUR_PM_BIT: u8 = 0x80;

pub(crate) fn format_applied_program_update_line(
    session_id: SessionId,
    applied_program_update: &HeadlessGbaLinkedSessionAppliedProgramUpdate,
) -> String {
    match applied_program_update {
        HeadlessGbaLinkedSessionAppliedProgramUpdate::Load(applied_program_load_update) => {
            format_applied_program_load_update_line(session_id, applied_program_load_update)
        }
        HeadlessGbaLinkedSessionAppliedProgramUpdate::UpdateCartridgeState(applied_program_update_cartridge_state) => {
            format_applied_program_update_cartridge_state_line(session_id, applied_program_update_cartridge_state)
        }
        HeadlessGbaLinkedSessionAppliedProgramUpdate::Clear(applied_program_clear_update) => {
            format_applied_program_clear_update_line(session_id, applied_program_clear_update)
        }
    }
}

pub(crate) fn format_machine_load_report_line(
    session_id: SessionId,
    console_index: usize,
    machine_load_report: &GbaProgramLoadReport,
    machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>,
    cartridge_rom_source_path: Option<&str>,
) -> String {
    format!(
        "load-report session={} console={} kind=GameBoyAdvance {} {} {}",
        session_id.0,
        console_index,
        format_program_load_report_fields(machine_load_report),
        format_optional_program_media_provenance_field(machine_media_provenance),
        format_optional_cartridge_rom_source_path_field(cartridge_rom_source_path),
    )
}

pub(crate) fn format_final_machine_media_line(
    session_id: SessionId,
    final_machine_media_view: HeadlessGbaLinkedSessionFinalMachineMediaView<'_>,
) -> String {
    format!(
        "final-media session={} console={} kind=GameBoyAdvance {} {} {}{}{}{}{}",
        session_id.0,
        final_machine_media_view.console_index(),
        format_optional_program_load_report_fields(final_machine_media_view.machine_load_report()),
        format_optional_program_media_provenance_field(final_machine_media_view.machine_media_provenance()),
        format_optional_cartridge_rom_source_path_field(final_machine_media_view.cartridge_rom_source_path()),
        format_final_machine_display_fragment(final_machine_media_view.machine_display_state()),
        format_final_machine_runtime_fragment(final_machine_media_view.machine_runtime_state()),
        format_final_machine_recent_hle_software_interrupt_fragment(final_machine_media_view.machine_recent_hle_software_interrupt_state()),
        format_final_machine_cartridge_hardware_fragment(final_machine_media_view),
    )
}

pub(crate) fn format_final_machine_execution_diagnostic_lines(
    session_id: SessionId,
    final_machine_media_view: HeadlessGbaLinkedSessionFinalMachineMediaView<'_>,
) -> Vec<String> {
    let Some(execution_diagnostic_report) = final_machine_media_view.machine_execution_diagnostic_report() else {
        return Vec::new();
    };

    let mut diagnostic_lines = Vec::new();
    append_prefixed_execution_diagnostic_lines(
        &mut diagnostic_lines,
        session_id,
        final_machine_media_view.console_index(),
        execution_diagnostic_report.register_snapshot_report(),
    );
    append_prefixed_execution_diagnostic_lines(
        &mut diagnostic_lines,
        session_id,
        final_machine_media_view.console_index(),
        execution_diagnostic_report.current_fetch_window_report(),
    );
    append_prefixed_execution_diagnostic_lines(
        &mut diagnostic_lines,
        session_id,
        final_machine_media_view.console_index(),
        execution_diagnostic_report.recent_data_load_report(),
    );
    append_prefixed_execution_diagnostic_lines(
        &mut diagnostic_lines,
        session_id,
        final_machine_media_view.console_index(),
        execution_diagnostic_report.recent_general_register_write_report(),
    );
    append_prefixed_execution_diagnostic_lines(
        &mut diagnostic_lines,
        session_id,
        final_machine_media_view.console_index(),
        execution_diagnostic_report.recent_control_transfer_report(),
    );
    append_prefixed_execution_diagnostic_lines(
        &mut diagnostic_lines,
        session_id,
        final_machine_media_view.console_index(),
        execution_diagnostic_report.recent_control_transfer_target_windows_report(),
    );
    diagnostic_lines
}

pub(crate) fn format_cartridge_save_writeback_line(
    session_id: SessionId,
    writeback_report: &HeadlessGbaLinkedSessionCartridgeSaveWritebackReport,
) -> String {
    let session_step_fragment = writeback_report
        .session_step_index()
        .map_or_else(String::new, |session_step_index| format!(" step={session_step_index}"));

    format!(
        "cartridge-save-writeback session={}{} console={} kind=GameBoyAdvance bytes={} path={:?} {} {} {}{}",
        session_id.0,
        session_step_fragment,
        writeback_report.console_index(),
        writeback_report.written_byte_count(),
        writeback_report.output_file_path(),
        format_optional_program_load_report_fields(writeback_report.machine_load_report()),
        format_optional_program_media_provenance_field(writeback_report.machine_media_provenance()),
        format_optional_cartridge_rom_source_path_field(writeback_report.cartridge_rom_source_path()),
        format_machine_cartridge_hardware_fragment(writeback_report.machine_cartridge_hardware_snapshot()),
    )
}

fn format_applied_program_load_update_line(
    session_id: SessionId,
    applied_program_load_update: &HeadlessGbaLinkedSessionAppliedProgramLoadUpdate,
) -> String {
    format!(
        "program-update session={} step={} console={} kind=GameBoyAdvance action=load {} {} {}{} {} {} {}{}",
        session_id.0,
        applied_program_load_update.session_step_index(),
        applied_program_load_update.console_index(),
        format_optional_program_load_report_fields_with_prefix("replaced-", applied_program_load_update.replaced_machine_load_report()),
        format_optional_program_media_provenance_field_with_prefix("replaced-", applied_program_load_update.replaced_machine_media_provenance()),
        format_optional_cartridge_rom_source_path_field_with_prefix("replaced-", applied_program_load_update.replaced_cartridge_rom_source_path()),
        format_machine_cartridge_hardware_fragment_with_prefix("replaced-", applied_program_load_update.replaced_machine_cartridge_hardware_snapshot()),
        format_program_load_report_fields(applied_program_load_update.machine_load_report()),
        format_optional_program_media_provenance_field(Some(applied_program_load_update.machine_media_provenance())),
        format_optional_cartridge_rom_source_path_field(applied_program_load_update.cartridge_rom_source_path()),
        format_machine_cartridge_hardware_fragment(applied_program_load_update.machine_cartridge_hardware_snapshot()),
    )
}

fn append_prefixed_execution_diagnostic_lines(
    diagnostic_lines: &mut Vec<String>,
    session_id: SessionId,
    console_index: usize,
    diagnostic_report: &str,
) {
    diagnostic_lines.extend(
        diagnostic_report
            .lines()
            .map(|diagnostic_line| format!("execution-diag session={} console={} {}", session_id.0, console_index, diagnostic_line)),
    );
}

fn format_applied_program_clear_update_line(
    session_id: SessionId,
    applied_program_clear_update: &HeadlessGbaLinkedSessionAppliedProgramClearUpdate,
) -> String {
    format!(
        "program-update session={} step={} console={} kind=GameBoyAdvance action=clear {} {} {}{} {} {} {}{}",
        session_id.0,
        applied_program_clear_update.session_step_index(),
        applied_program_clear_update.console_index(),
        format_optional_program_load_report_fields_with_prefix("cleared-", applied_program_clear_update.cleared_machine_load_report()),
        format_optional_program_media_provenance_field_with_prefix("cleared-", applied_program_clear_update.cleared_machine_media_provenance()),
        format_optional_cartridge_rom_source_path_field_with_prefix("cleared-", applied_program_clear_update.cleared_cartridge_rom_source_path()),
        format_machine_cartridge_hardware_fragment_with_prefix("cleared-", applied_program_clear_update.cleared_machine_cartridge_hardware_snapshot(),),
        format_optional_program_load_report_fields(applied_program_clear_update.machine_load_report_after_clear()),
        format_optional_program_media_provenance_field(applied_program_clear_update.machine_media_provenance_after_clear()),
        format_optional_cartridge_rom_source_path_field(applied_program_clear_update.cartridge_rom_source_path_after_clear()),
        format_machine_cartridge_hardware_fragment(applied_program_clear_update.machine_cartridge_hardware_snapshot_after_clear()),
    )
}

fn format_applied_program_update_cartridge_state_line(
    session_id: SessionId,
    applied_program_update_cartridge_state: &HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate,
) -> String {
    let action = format_cartridge_state_update_action(applied_program_update_cartridge_state);
    let replaced_cartridge_save_field = format!("replaced-cartridge-save={}", applied_program_update_cartridge_state.replaced_cartridge_save());
    let cartridge_hardware_fields = format_cartridge_hardware_update_fields(applied_program_update_cartridge_state);

    format!(
        "program-update session={} step={} console={} kind=GameBoyAdvance action={} {} queued-scan-cards={}{} {} {} {}{}",
        session_id.0,
        applied_program_update_cartridge_state.session_step_index(),
        applied_program_update_cartridge_state.console_index(),
        action,
        replaced_cartridge_save_field,
        applied_program_update_cartridge_state.queued_scan_card_count(),
        cartridge_hardware_fields,
        format_program_load_report_fields(applied_program_update_cartridge_state.machine_load_report()),
        format_optional_program_media_provenance_field(Some(applied_program_update_cartridge_state.machine_media_provenance())),
        format_optional_cartridge_rom_source_path_field(applied_program_update_cartridge_state.cartridge_rom_source_path()),
        format_machine_cartridge_hardware_fragment(applied_program_update_cartridge_state.machine_cartridge_hardware_snapshot()),
    )
}

fn format_cartridge_state_update_action(
    applied_program_update_cartridge_state: &HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate
) -> &'static str {
    match (
        applied_program_update_cartridge_state.replaced_cartridge_save(),
        applied_program_update_cartridge_state.queued_scan_card_count(),
        applied_program_update_cartridge_state.light_sensor_luminance_level(),
        applied_program_update_cartridge_state.gyro_sensor_sample(),
        applied_program_update_cartridge_state.tilt_sensor_sample_levels(),
        applied_program_update_cartridge_state.e_reader_scan_enabled(),
        applied_program_update_cartridge_state.e_reader_scan_height(),
        applied_program_update_cartridge_state.advanced_e_reader_scanline(),
        applied_program_update_cartridge_state.reset_e_reader(),
    ) {
        (true, 0, None, None, None, None, None, false, false) => "load-cartridge-save",
        (false, scan_card_count, None, None, None, None, None, false, false) if scan_card_count > 0 => "queue-e-reader-scan-cards",
        (false, 0, Some(_), None, None, None, None, false, false) => "set-light-sensor-luminance",
        (false, 0, None, Some(_), None, None, None, false, false) => "set-gyro-sensor-sample",
        (false, 0, None, None, Some(_), None, None, false, false) => "set-tilt-sensor-samples",
        (false, 0, None, None, None, Some(_), None, false, false) => "set-e-reader-scan-enabled",
        (false, 0, None, None, None, None, Some(_), false, false) => "set-e-reader-scan-height",
        (false, 0, None, None, None, None, None, true, false) => "advance-e-reader-scanline",
        (false, 0, None, None, None, None, None, false, true) => "reset-e-reader",
        _ => "update-cartridge-state",
    }
}

fn format_cartridge_hardware_update_fields(
    applied_program_update_cartridge_state: &HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate
) -> String {
    let mut fields = String::new();

    if let Some(light_sensor_luminance_level) = applied_program_update_cartridge_state.light_sensor_luminance_level() {
        fields.push_str(&format!(" light-sensor-luminance={light_sensor_luminance_level}"));
    }
    if let Some(gyro_sensor_sample) = applied_program_update_cartridge_state.gyro_sensor_sample() {
        fields.push_str(&format!(" gyro-sensor-sample=0x{gyro_sensor_sample:04X}"));
    }
    if let Some((tilt_sensor_x_sample, tilt_sensor_y_sample)) = applied_program_update_cartridge_state.tilt_sensor_sample_levels() {
        fields.push_str(&format!(
            " tilt-sensor-x-sample=0x{tilt_sensor_x_sample:04X} tilt-sensor-y-sample=0x{tilt_sensor_y_sample:04X}"
        ));
    }
    if let Some(scan_enabled) = applied_program_update_cartridge_state.e_reader_scan_enabled() {
        fields.push_str(&format!(" e-reader-scan-enabled={scan_enabled}"));
    }
    if let Some(scan_height) = applied_program_update_cartridge_state.e_reader_scan_height() {
        fields.push_str(&format!(" e-reader-scan-height={scan_height}"));
    }
    if applied_program_update_cartridge_state.advanced_e_reader_scanline() {
        fields.push_str(" e-reader-scanline-advanced=true");
    }
    if applied_program_update_cartridge_state.reset_e_reader() {
        fields.push_str(" e-reader-reset=true");
    }

    fields
}

fn format_program_load_report_fields(machine_load_report: &GbaProgramLoadReport) -> String {
    format!(
        "boot={} firmware={} cartridge={}",
        format!("{:?}", machine_load_report.boot_path()),
        format_firmware_metadata(machine_load_report.firmware_metadata()),
        format_cartridge_metadata(machine_load_report.cartridge_metadata()),
    )
}

fn format_optional_program_load_report_fields(machine_load_report: Option<&GbaProgramLoadReport>) -> String {
    machine_load_report.map_or_else(|| "boot=none firmware=none cartridge=none".to_owned(), format_program_load_report_fields)
}

fn format_optional_program_load_report_fields_with_prefix(
    prefix: &str,
    machine_load_report: Option<&GbaProgramLoadReport>,
) -> String {
    let boot_value = machine_load_report
        .map(|machine_load_report| format!("{:?}", machine_load_report.boot_path()))
        .unwrap_or_else(|| "none".to_owned());
    let firmware_value = machine_load_report
        .map(|machine_load_report| format_firmware_metadata(machine_load_report.firmware_metadata()))
        .unwrap_or_else(|| "none".to_owned());
    let cartridge_value = machine_load_report
        .map(|machine_load_report| format_cartridge_metadata(machine_load_report.cartridge_metadata()))
        .unwrap_or_else(|| "none".to_owned());

    format!("{prefix}boot={boot_value} {prefix}firmware={firmware_value} {prefix}cartridge={cartridge_value}")
}

fn format_optional_program_media_provenance_field(machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>) -> String {
    format_optional_program_media_provenance_field_with_prefix("", machine_media_provenance)
}

fn format_optional_program_media_provenance_field_with_prefix(
    prefix: &str,
    machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>,
) -> String {
    format!(
        "{prefix}source={}",
        machine_media_provenance.map_or("none", HeadlessGbaLinkedSessionProgramMediaProvenance::output_label)
    )
}

fn format_optional_cartridge_rom_source_path_field(cartridge_rom_source_path: Option<&str>) -> String {
    format_optional_cartridge_rom_source_path_field_with_prefix("", cartridge_rom_source_path)
}

fn format_optional_cartridge_rom_source_path_field_with_prefix(
    prefix: &str,
    cartridge_rom_source_path: Option<&str>,
) -> String {
    match cartridge_rom_source_path {
        Some(cartridge_rom_source_path) => format!("{prefix}cartridge-source-path={cartridge_rom_source_path:?}"),
        None => format!("{prefix}cartridge-source-path=none"),
    }
}

fn format_final_machine_cartridge_hardware_fragment(final_machine_media_view: HeadlessGbaLinkedSessionFinalMachineMediaView<'_>) -> String {
    format_machine_cartridge_hardware_fragment(final_machine_media_view.machine_cartridge_hardware_snapshot())
}

fn format_final_machine_display_fragment(machine_display_state: Option<GbaMachineDisplayState>) -> String {
    let Some(machine_display_state) = machine_display_state else {
        return String::new();
    };

    let background_enable_bits = [
        machine_display_state.background_0_enabled(),
        machine_display_state.background_1_enabled(),
        machine_display_state.background_2_enabled(),
        machine_display_state.background_3_enabled(),
    ]
    .into_iter()
    .map(enabled_to_binary_digit)
    .collect::<String>();
    let window_enable_bits = [
        machine_display_state.window_0_enabled(),
        machine_display_state.window_1_enabled(),
        machine_display_state.object_window_enabled(),
    ]
    .into_iter()
    .map(enabled_to_binary_digit)
    .collect::<String>();

    format!(
        " display(dispcnt=0x{:04X},mode={},frame={},blank={},bg={},obj={},win={},backdrop=0x{:04X},dispstat=0x{:04X},vcount={})",
        machine_display_state.display_control_raw_value(),
        machine_display_state.display_mode(),
        enabled_to_binary_digit(machine_display_state.frame_select()),
        enabled_to_binary_digit(machine_display_state.forced_blank()),
        background_enable_bits,
        enabled_to_binary_digit(machine_display_state.objects_enabled()),
        window_enable_bits,
        machine_display_state.backdrop_color_raw_value(),
        machine_display_state.display_status_raw_value(),
        machine_display_state.vertical_count(),
    )
}

fn format_final_machine_runtime_fragment(machine_runtime_state: Option<GbaMachineRuntimeState>) -> String {
    let Some(machine_runtime_state) = machine_runtime_state else {
        return String::new();
    };

    let current_instruction_address = machine_runtime_state.current_instruction_address().map_or_else(
        || "none".to_owned(),
        |current_instruction_address| format!("0x{current_instruction_address:08X}"),
    );
    let low_power_state = machine_runtime_state
        .low_power_state()
        .map_or("none", format_low_power_state);
    let pending_intr_wait_mask = machine_runtime_state
        .pending_no_bios_intr_wait_interrupt_mask()
        .map_or_else(|| "none".to_owned(), |pending_intr_wait_mask| format!("0x{pending_intr_wait_mask:04X}"));

    format!(
        " cpu(exec={},pc={},mode={:?},priv={:?},irq_disabled={},low_power={},pending_intr_wait={}) irq(ime=0x{:04X},ie=0x{:04X},if=0x{:04X},postflg=0x{:02X})",
        enabled_to_binary_digit(machine_runtime_state.execution_enabled()),
        current_instruction_address,
        machine_runtime_state.execution_mode(),
        machine_runtime_state.privilege_mode(),
        enabled_to_binary_digit(machine_runtime_state.irq_disabled()),
        low_power_state,
        pending_intr_wait_mask,
        machine_runtime_state.master_interrupt_enable_raw_value(),
        machine_runtime_state.interrupt_enable_raw_value(),
        machine_runtime_state.interrupt_request_raw_value(),
        machine_runtime_state.post_boot_flag(),
    )
}

fn format_final_machine_recent_hle_software_interrupt_fragment(
    machine_recent_hle_software_interrupt_state: Option<&GbaMachineRecentHleSoftwareInterruptState>
) -> String {
    let Some(machine_recent_hle_software_interrupt_state) = machine_recent_hle_software_interrupt_state else {
        return String::new();
    };
    if machine_recent_hle_software_interrupt_state.is_empty() {
        return " hle=none".to_owned();
    }

    let recent_hle_entries = machine_recent_hle_software_interrupt_state
        .entries()
        .iter()
        .map(|recent_hle_entry| {
            let repeat_suffix = if recent_hle_entry.repeat_count() == 1 {
                String::new()
            } else {
                format!("(x{})", recent_hle_entry.repeat_count())
            };
            format!(
                "{:?}@0x{:08X}:{}{}",
                recent_hle_entry.execution_mode(),
                recent_hle_entry.instruction_address(),
                recent_hle_entry.software_interrupt_summary(),
                repeat_suffix,
            )
        })
        .collect::<Vec<_>>()
        .join("|");

    format!(" hle={recent_hle_entries}")
}

fn format_low_power_state(low_power_state: GbaMachineLowPowerState) -> &'static str {
    match low_power_state {
        GbaMachineLowPowerState::Halt => "Halt",
        GbaMachineLowPowerState::Stop => "Stop",
    }
}

fn format_machine_cartridge_hardware_fragment(machine_cartridge_hardware_snapshot: Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot>) -> String {
    format_machine_cartridge_hardware_fragment_with_prefix("", machine_cartridge_hardware_snapshot)
}

fn format_machine_cartridge_hardware_fragment_with_prefix(
    prefix: &str,
    machine_cartridge_hardware_snapshot: Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot>,
) -> String {
    let Some(machine_cartridge_hardware_snapshot) = machine_cartridge_hardware_snapshot else {
        return String::new();
    };

    let provisioned_hardware = [
        (machine_cartridge_hardware_snapshot.provisioned_rtc_gpio(), "RtcBackedGpio"),
        (machine_cartridge_hardware_snapshot.provisioned_e_reader(), "EReader"),
        (machine_cartridge_hardware_snapshot.provisioned_light_sensor(), "LightSensor"),
        (machine_cartridge_hardware_snapshot.provisioned_gyro_sensor(), "GyroSensor"),
        (machine_cartridge_hardware_snapshot.provisioned_rumble(), "Rumble"),
        (machine_cartridge_hardware_snapshot.provisioned_tilt_sensor(), "TiltSensor"),
    ]
    .into_iter()
    .filter_map(|(enabled, hardware_name)| enabled.then_some(hardware_name))
    .collect::<Vec<_>>();

    let mut fragment = String::new();
    if !provisioned_hardware.is_empty() {
        fragment.push_str(&format!(" {prefix}provisioned_hardware={}", provisioned_hardware.join("|")));
    }
    if let Some(eeprom_state) = machine_cartridge_hardware_snapshot.eeprom_state() {
        fragment.push_str(&format!(" {prefix}eeprom={}", format_eeprom_state_fragment(eeprom_state)));
    }
    if machine_cartridge_hardware_snapshot.provisioned_e_reader() {
        if machine_cartridge_hardware_snapshot.e_reader_scan_enabled()
            || machine_cartridge_hardware_snapshot.e_reader_scan_x() != 0
            || machine_cartridge_hardware_snapshot.e_reader_scan_y() != 0
            || machine_cartridge_hardware_snapshot.e_reader_configured_scan_height() != 0
            || machine_cartridge_hardware_snapshot.e_reader_current_scanline_block_loaded()
            || machine_cartridge_hardware_snapshot.e_reader_activated_scan_card_count() != 0
            || machine_cartridge_hardware_snapshot.e_reader_queued_scan_card_count() != 0
            || machine_cartridge_hardware_snapshot.e_reader_active_scan_card_scanline_block_count() != 0
            || machine_cartridge_hardware_snapshot.e_reader_remaining_scanline_block_count() != 0
        {
            let activated_scan_card_count = machine_cartridge_hardware_snapshot.e_reader_activated_scan_card_count();
            let queued_scan_card_count = machine_cartridge_hardware_snapshot.e_reader_queued_scan_card_count();
            let active_scan_card_scanline_block_count = machine_cartridge_hardware_snapshot.e_reader_active_scan_card_scanline_block_count();
            let served_scanline_block_count =
                active_scan_card_scanline_block_count.saturating_sub(machine_cartridge_hardware_snapshot.e_reader_remaining_scanline_block_count());
            let queued_scan_card_fragment = if queued_scan_card_count == 0 {
                String::new()
            } else {
                format!(",queued_scan_cards={queued_scan_card_count}")
            };
            let active_scan_card_fragment = if activated_scan_card_count == 0 {
                String::new()
            } else {
                format!(
                    ",active_scan_card={activated_scan_card_count}/{}",
                    activated_scan_card_count + queued_scan_card_count
                )
            };
            let scanline_block_progress_fragment = if active_scan_card_scanline_block_count == 0 {
                String::new()
            } else {
                format!(",served_scanline_blocks={served_scanline_block_count}/{active_scan_card_scanline_block_count}")
            };
            fragment.push_str(&format!(
                " {prefix}e_reader_scan={}(x={},y={},height={},current_scanline_block={},remaining_scanline_blocks={}{}{}{})",
                if machine_cartridge_hardware_snapshot.e_reader_scan_enabled() {
                    "active"
                } else {
                    "idle"
                },
                machine_cartridge_hardware_snapshot.e_reader_scan_x(),
                machine_cartridge_hardware_snapshot.e_reader_scan_y(),
                machine_cartridge_hardware_snapshot.e_reader_configured_scan_height(),
                if machine_cartridge_hardware_snapshot.e_reader_current_scanline_block_loaded() {
                    "loaded"
                } else {
                    "empty"
                },
                machine_cartridge_hardware_snapshot.e_reader_remaining_scanline_block_count(),
                queued_scan_card_fragment,
                active_scan_card_fragment,
                scanline_block_progress_fragment,
            ));
        }
    }
    if machine_cartridge_hardware_snapshot.provisioned_rumble() || machine_cartridge_hardware_snapshot.rumble_active() {
        fragment.push_str(&format!(
            " {prefix}rumble={}",
            if machine_cartridge_hardware_snapshot.rumble_active() {
                "active"
            } else {
                "inactive"
            }
        ));
    }
    if let Some(rtc_control) = machine_cartridge_hardware_snapshot.rtc_control() {
        fragment.push_str(&format!(" {prefix}rtc-control=0x{rtc_control:02X}"));
    }
    if let Some(rtc_time_bytes) = machine_cartridge_hardware_snapshot.rtc_time_bytes() {
        let decoded_hour = decode_rtc_hour_byte(rtc_time_bytes[4], machine_cartridge_hardware_snapshot.rtc_control());
        fragment.push_str(&format!(
            " {prefix}rtc-date=20{:02}-{:02}-{:02} {prefix}rtc-weekday={} {prefix}rtc-time={:02}:{:02}:{:02}",
            decode_bcd_byte(rtc_time_bytes[0]),
            decode_bcd_byte(rtc_time_bytes[1]),
            decode_bcd_byte(rtc_time_bytes[2]),
            decode_bcd_byte(rtc_time_bytes[3]),
            decoded_hour,
            decode_bcd_byte(rtc_time_bytes[5]),
            decode_bcd_byte(rtc_time_bytes[6]),
        ));
    }
    if let Some(light_sensor_luminance_level) = machine_cartridge_hardware_snapshot.light_sensor_luminance_level() {
        fragment.push_str(&format!(" {prefix}light-sensor-luminance={light_sensor_luminance_level}"));
    }
    if let Some(gyro_sensor_sample) = machine_cartridge_hardware_snapshot.gyro_sensor_sample() {
        fragment.push_str(&format!(" {prefix}gyro-sensor-sample=0x{gyro_sensor_sample:04X}"));
    }
    if let Some((tilt_sensor_x_sample, tilt_sensor_y_sample)) = machine_cartridge_hardware_snapshot.tilt_sensor_sample_levels() {
        fragment.push_str(&format!(
            " {prefix}tilt-sensor-x-sample=0x{tilt_sensor_x_sample:04X} {prefix}tilt-sensor-y-sample=0x{tilt_sensor_y_sample:04X}"
        ));
    }

    fragment
}

fn format_eeprom_state_fragment(eeprom_state: GbaCartridgeEepromState) -> String {
    format!(
        "({cmd},busy={},settle={},read_bits_remaining={},read_bit_addr=0x{:08X},write_bit_addr=0x{:08X},size={}B)",
        enabled_to_binary_digit(eeprom_state.busy()),
        eeprom_state.settle_remaining_cycles(),
        eeprom_state.read_bits_remaining(),
        eeprom_state.read_bit_address(),
        eeprom_state.write_bit_address(),
        eeprom_state.storage_byte_count(),
        cmd = format_eeprom_command(eeprom_state.command()),
    )
}

fn format_eeprom_command(command: GbaCartridgeEepromCommandState) -> &'static str {
    match command {
        GbaCartridgeEepromCommandState::None => "cmd=None",
        GbaCartridgeEepromCommandState::Pending => "cmd=Pending",
        GbaCartridgeEepromCommandState::Write => "cmd=Write",
        GbaCartridgeEepromCommandState::ReadPending => "cmd=ReadPending",
        GbaCartridgeEepromCommandState::Read => "cmd=Read",
    }
}

fn enabled_to_binary_digit(enabled: bool) -> char {
    if enabled { '1' } else { '0' }
}

fn decode_bcd_byte(value: u8) -> u8 {
    ((value >> 4) * 10) + (value & 0x0F)
}

fn decode_rtc_hour_byte(
    packed_hour: u8,
    rtc_control: Option<u8>,
) -> u8 {
    if rtc_control.unwrap_or(GBA_RTC_CONTROL_HOUR24_BIT) & GBA_RTC_CONTROL_HOUR24_BIT != 0 {
        return decode_bcd_byte(packed_hour);
    }

    let unpacked_twelve_hour = decode_bcd_byte(packed_hour & !GBA_RTC_HOUR_PM_BIT) % 12;
    if (packed_hour & GBA_RTC_HOUR_PM_BIT) != 0 {
        unpacked_twelve_hour + 12
    } else {
        unpacked_twelve_hour
    }
}

fn format_firmware_metadata(firmware_metadata: Option<&GbaFirmwareLoadMetadata>) -> String {
    match firmware_metadata {
        Some(firmware_metadata) => {
            format!("{:?}(checksum=0x{:08X})", firmware_metadata.image_kind(), firmware_metadata.bios_checksum())
        }
        None => "none".to_owned(),
    }
}

fn format_cartridge_metadata(cartridge_metadata: Option<&GbaCartridgeLoadMetadata>) -> String {
    match cartridge_metadata {
        Some(cartridge_metadata) => {
            let cartridge_header = cartridge_metadata.header();
            let save_type_fragment = format_cartridge_save_type_fragment(cartridge_metadata);
            let rtc_gpio_fragment = format_cartridge_rtc_gpio_fragment(cartridge_metadata);
            let required_hardware_fragment = format_required_hardware_fragment(cartridge_metadata);
            let unhandled_required_hardware_fragment = format_unhandled_required_hardware_fragment(cartridge_metadata);
            let e_reader_scan_card_fragment = format_e_reader_scan_card_fragment(cartridge_metadata);
            let pristine_rom_byte_fragment = format!(",pristine_rom_bytes={}", cartridge_metadata.pristine_rom_byte_count());
            format!(
                "{}(code={},maker={}{}{}{}{}{}{},visible_rom_bytes={},header_check={})",
                cartridge_header.game_title_text(),
                cartridge_header.game_code_text(),
                cartridge_header.maker_code_text(),
                save_type_fragment,
                rtc_gpio_fragment,
                required_hardware_fragment,
                unhandled_required_hardware_fragment,
                e_reader_scan_card_fragment,
                pristine_rom_byte_fragment,
                cartridge_metadata.visible_rom_byte_count(),
                if cartridge_header.has_valid_complement_check() { "valid" } else { "invalid" }
            )
        }
        None => "none".to_owned(),
    }
}

fn format_cartridge_save_type_fragment(cartridge_metadata: &GbaCartridgeLoadMetadata) -> String {
    match (cartridge_metadata.provisioned_save_type(), cartridge_metadata.detected_save_type()) {
        (None, None) => String::new(),
        (Some(provisioned_save_type), Some(detected_save_type)) if provisioned_save_type == detected_save_type => format!(",save={provisioned_save_type:?}"),
        (Some(provisioned_save_type), detected_save_type) => {
            let detected_save_type_text = detected_save_type
                .map(|detected_save_type| format!("{detected_save_type:?}"))
                .unwrap_or_else(|| "none".to_owned());
            format!(",save={provisioned_save_type:?}(detected={})", detected_save_type_text)
        }
        (None, Some(detected_save_type)) => format!(",save=none(detected={detected_save_type:?})"),
    }
}

fn format_cartridge_rtc_gpio_fragment(cartridge_metadata: &GbaCartridgeLoadMetadata) -> String {
    match (cartridge_metadata.provisioned_rtc_backed_gpio(), cartridge_metadata.detected_rtc_backed_gpio()) {
        (false, false) => String::new(),
        (true, true) => ",rtc_gpio=enabled".to_owned(),
        (true, false) => ",rtc_gpio=enabled(detected=false)".to_owned(),
        (false, true) => ",rtc_gpio=disabled(detected=true)".to_owned(),
    }
}

fn format_required_hardware_fragment(cartridge_metadata: &GbaCartridgeLoadMetadata) -> String {
    format_hardware_feature_list_fragment("required_hardware", cartridge_metadata.required_hardware_features())
}

fn format_unhandled_required_hardware_fragment(cartridge_metadata: &GbaCartridgeLoadMetadata) -> String {
    format_hardware_feature_list_fragment("unhandled_required_hardware", cartridge_metadata.unhandled_required_hardware_features())
}

fn format_hardware_feature_list_fragment(
    field_name: &str,
    hardware_features: &[GbaCartridgeHardwareFeature],
) -> String {
    if hardware_features.is_empty() {
        return String::new();
    }

    let feature_names = hardware_features
        .iter()
        .map(|hardware_feature| format!("{hardware_feature:?}"))
        .collect::<Vec<_>>()
        .join("|");
    format!(",{field_name}={feature_names}")
}

fn format_e_reader_scan_card_fragment(cartridge_metadata: &GbaCartridgeLoadMetadata) -> String {
    if !cartridge_metadata.provisioned_e_reader() {
        return String::new();
    }

    format!(",e_reader_scan_cards={}", cartridge_metadata.queued_e_reader_scan_card_count())
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmExecutionMode;
    use emulation_gba_loader::{GbaProgramLoadReport, GbaProgramLoadRequest, GbaProgramLoader};
    use emulation_gba_machine::{GbaMachineDisplayState, GbaMachineExecutionDiagnosticReport, GbaMachineRecentHleSoftwareInterruptState};
    use emulation_session_types::SessionId;

    use super::{
        format_applied_program_update_line, format_cartridge_save_writeback_line, format_final_machine_execution_diagnostic_lines,
        format_final_machine_media_line, format_machine_load_report_line,
    };
    use crate::headless_gba_linked_session_applied_program_update::{
        HeadlessGbaLinkedSessionAppliedProgramClearUpdate, HeadlessGbaLinkedSessionAppliedProgramLoadUpdate, HeadlessGbaLinkedSessionAppliedProgramUpdate,
        HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate,
    };
    use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackReport;
    use crate::headless_gba_linked_session_machine_media_snapshot::{
        HeadlessGbaLinkedSessionFinalMachineMediaView, HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot, HeadlessGbaLinkedSessionMachineMediaSnapshot,
    };
    use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;
    use crate::headless_gba_test_media::{build_boktai_test_cartridge_rom, build_test_cartridge_rom, build_test_cartridge_rom_with_game_code};

    #[test]
    fn machine_load_report_formatter_marks_provisioned_save_type_when_detection_is_missing() {
        let machine_load_report = load_report_for_signatureless_cartridge_seeded_with_save_bytes();

        let formatted_line = format_machine_load_report_line(
            SessionId(201),
            0,
            &machine_load_report,
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            None,
        );

        assert!(formatted_line.contains("save=Eeprom(detected=none)"));
        assert!(formatted_line.contains("source=owner-provided"));
        assert!(formatted_line.ends_with("cartridge-source-path=none"));
    }

    #[test]
    fn cartridge_save_writeback_formatter_reports_step_scoped_machine_media_state() {
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
            Some(load_report_for_boktai_cartridge()),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:\\media\\boktai.gba".to_owned()),
        )
        .with_cartridge_hardware_snapshot(Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
            false, false, true, false, false, false, false, 0, 0, 0, false, 0, 0, 0, 0, false,
        )));
        let writeback_report =
            HeadlessGbaLinkedSessionCartridgeSaveWritebackReport::new(0, Some(4), machine_media_snapshot, "C:\\captures\\console-0.sav".to_owned(), 0x8000);

        let formatted_line = format_cartridge_save_writeback_line(SessionId(218), &writeback_report);

        assert!(formatted_line.contains("cartridge-save-writeback session=218 step=4 console=0 kind=GameBoyAdvance bytes=32768"));
        assert!(formatted_line.contains("path=\"C:\\\\captures\\\\console-0.sav\""));
        assert!(formatted_line.contains("boot=SkipBios"));
        assert!(formatted_line.contains("source=owner-provided"));
        assert!(formatted_line.contains("cartridge-source-path=\"C:\\\\media\\\\boktai.gba\""));
        assert!(formatted_line.ends_with("provisioned_hardware=LightSensor"));
    }

    #[test]
    fn applied_program_load_formatter_quotes_source_path() {
        let machine_load_report = load_report_for_signature_backed_sram_cartridge();
        let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(HeadlessGbaLinkedSessionAppliedProgramLoadUpdate::new(
            3,
            1,
            HeadlessGbaLinkedSessionMachineMediaSnapshot::default(),
            machine_load_report,
            None,
            HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
            Some("C:\\media\\replacement.gba".to_owned()),
        ));

        let formatted_line = format_applied_program_update_line(SessionId(202), &applied_program_update);

        assert!(formatted_line.contains("program-update session=202 step=3 console=1 kind=GameBoyAdvance action=load"));
        assert!(formatted_line.contains("replaced-boot=none"));
        assert!(formatted_line.contains("replaced-source=none"));
        assert!(formatted_line.contains("save=Sram"));
        assert!(formatted_line.ends_with("cartridge-source-path=\"C:\\\\media\\\\replacement.gba\""));
    }

    #[test]
    fn applied_program_load_formatter_reports_replaced_media_and_post_load_state() {
        let replaced_machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
            Some(load_report_for_e_reader_cartridge_with_queued_scan_cards()),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::DriverProvided),
            Some("C:\\media\\old-ereader.gba".to_owned()),
        )
        .with_cartridge_hardware_snapshot(Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
            false, true, false, false, false, false, true, 210, 3, 14, true, 1, 1, 18, 17, false,
        )));
        let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(HeadlessGbaLinkedSessionAppliedProgramLoadUpdate::new(
            4,
            0,
            replaced_machine_media_snapshot,
            load_report_for_boktai_cartridge(),
            Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
                false, false, true, false, false, false, false, 0, 0, 0, false, 0, 0, 0, 0, false,
            )),
            HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
            Some("C:\\media\\boktai.gba".to_owned()),
        ));

        let formatted_line = format_applied_program_update_line(SessionId(217), &applied_program_update);

        assert!(formatted_line.contains("action=load"));
        assert!(formatted_line.contains("replaced-boot=SkipBios"));
        assert!(formatted_line.contains("replaced-source=driver-provided"));
        assert!(formatted_line.contains("replaced-cartridge-source-path=\"C:\\\\media\\\\old-ereader.gba\""));
        assert!(formatted_line.contains("replaced-provisioned_hardware=EReader"));
        assert!(formatted_line.contains("replaced-e_reader_scan=active("));
        assert!(formatted_line.contains("source=owner-provided"));
        assert!(formatted_line.contains("cartridge-source-path=\"C:\\\\media\\\\boktai.gba\""));
        assert!(formatted_line.ends_with("provisioned_hardware=LightSensor"));
    }

    #[test]
    fn applied_program_clear_formatter_reports_cleared_media_and_blank_post_clear_state() {
        let cleared_machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
            Some(load_report_for_e_reader_cartridge_with_queued_scan_cards()),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:\\media\\ereader.gba".to_owned()),
        )
        .with_cartridge_hardware_snapshot(Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
            false, true, false, false, false, false, true, 210, 3, 14, true, 1, 1, 18, 17, false,
        )));
        let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(HeadlessGbaLinkedSessionAppliedProgramClearUpdate::new(
            4,
            0,
            cleared_machine_media_snapshot,
            HeadlessGbaLinkedSessionMachineMediaSnapshot::default(),
        ));

        let formatted_line = format_applied_program_update_line(SessionId(216), &applied_program_update);

        assert!(formatted_line.contains("action=clear"));
        assert!(formatted_line.contains("cleared-boot=SkipBios"));
        assert!(formatted_line.contains("cleared-source=owner-provided"));
        assert!(formatted_line.contains("cleared-cartridge-source-path=\"C:\\\\media\\\\ereader.gba\""));
        assert!(formatted_line.contains("cleared-provisioned_hardware=EReader"));
        assert!(formatted_line.contains("cleared-e_reader_scan=active("));
        assert!(formatted_line.ends_with("boot=none firmware=none cartridge=none source=none cartridge-source-path=none"));
    }

    #[test]
    fn machine_load_report_formatter_includes_queued_e_reader_scan_card_counts() {
        let machine_load_report = load_report_for_e_reader_cartridge_with_queued_scan_cards();

        let formatted_line = format_machine_load_report_line(
            SessionId(203),
            0,
            &machine_load_report,
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:\\media\\ereader.gba"),
        );

        assert!(formatted_line.contains("e_reader_scan_cards=2"));
        assert!(formatted_line.ends_with("cartridge-source-path=\"C:\\\\media\\\\ereader.gba\""));
    }

    #[test]
    fn machine_load_report_formatter_reports_rtc_override_state_and_required_hardware() {
        let machine_load_report = load_report_for_rtc_override_cartridge();

        let formatted_line = format_machine_load_report_line(
            SessionId(209),
            0,
            &machine_load_report,
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:\\media\\rtc.gba"),
        );

        assert!(formatted_line.contains("rtc_gpio=enabled(detected=false)"));
        assert!(formatted_line.contains("required_hardware=RtcBackedGpio"));
        assert!(formatted_line.ends_with("cartridge-source-path=\"C:\\\\media\\\\rtc.gba\""));
    }

    #[test]
    fn machine_load_report_formatter_reports_mixed_required_hardware() {
        let machine_load_report = load_report_for_mixed_rumble_and_gyro_cartridge();

        let formatted_line = format_machine_load_report_line(
            SessionId(210),
            0,
            &machine_load_report,
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            None,
        );

        assert!(formatted_line.contains("required_hardware=Rumble|GyroSensor"));
        assert!(!formatted_line.contains("unhandled_required_hardware="));
        assert!(formatted_line.ends_with("cartridge-source-path=none"));
    }

    #[test]
    fn final_machine_media_formatter_reports_live_cartridge_hardware_state() {
        let machine_load_report = load_report_for_mixed_rumble_and_gyro_cartridge();
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
            Some(machine_load_report),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:\\media\\warioware.gba".to_owned()),
        )
        .with_cartridge_hardware_snapshot(Some(
            HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(false, false, false, true, true, false, false, 0, 0, 0, false, 0, 0, 0, 0, true)
                .with_gyro_sensor_sample(Some(0x0ABC)),
        ));

        let formatted_line = format_final_machine_media_line(SessionId(211), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

        assert!(formatted_line.contains("provisioned_hardware=GyroSensor|Rumble"));
        assert!(formatted_line.contains("rumble=active"));
        assert!(formatted_line.contains("gyro-sensor-sample=0x0ABC"));
        assert!(formatted_line.ends_with("provisioned_hardware=GyroSensor|Rumble rumble=active gyro-sensor-sample=0x0ABC"));
    }

    #[test]
    fn final_machine_media_formatter_reports_live_eeprom_state() {
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(None, None, None).with_cartridge_hardware_snapshot(Some(
            HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(false, false, false, false, false, false, false, 0, 0, 0, false, 0, 0, 0, 0, false)
                .with_eeprom_state(Some(emulation_gba_machine::GbaCartridgeEepromState::new(
                    emulation_gba_machine::GbaCartridgeEepromCommandState::ReadPending,
                    true,
                    113_000,
                    0,
                    0x0000_00C0,
                    0x0000_0100,
                    512,
                ))),
        ));

        let formatted_line = format_final_machine_media_line(SessionId(225), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

        assert!(
            formatted_line
                .contains("eeprom=(cmd=ReadPending,busy=1,settle=113000,read_bits_remaining=0,read_bit_addr=0x000000C0,write_bit_addr=0x00000100,size=512B)")
        );
        assert!(
            formatted_line
                .ends_with("eeprom=(cmd=ReadPending,busy=1,settle=113000,read_bits_remaining=0,read_bit_addr=0x000000C0,write_bit_addr=0x00000100,size=512B)")
        );
    }

    #[test]
    fn final_machine_media_formatter_reports_live_display_state() {
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(None, None, None).with_display_state(Some(GbaMachineDisplayState::new(
            0xB595, 0x0336, 44, 0x7FFF, 5, true, true, true, false, true, false, true, true, false, true,
        )));

        let formatted_line = format_final_machine_media_line(SessionId(221), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

        assert!(formatted_line.contains("boot=none firmware=none cartridge=none"));
        assert!(formatted_line.contains("source=none"));
        assert!(formatted_line.contains("cartridge-source-path=none"));
        assert!(formatted_line.ends_with("display(dispcnt=0xB595,mode=5,frame=1,blank=1,bg=1010,obj=1,win=101,backdrop=0x7FFF,dispstat=0x0336,vcount=44)"));
    }

    #[test]
    fn final_machine_media_formatter_reports_live_runtime_state() {
        let machine = emulation_gba_machine::GbaMachine::new().unwrap();
        let machine_media_snapshot =
            HeadlessGbaLinkedSessionMachineMediaSnapshot::new(None, None, None).with_runtime_state(Some(machine.runtime_state().unwrap()));

        let formatted_line = format_final_machine_media_line(SessionId(222), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

        assert!(formatted_line.contains("cpu(exec=0,pc=none,mode=Arm,priv=System,irq_disabled=0,low_power=none,pending_intr_wait=none)"));
        assert!(formatted_line.ends_with("irq(ime=0x0000,ie=0x0000,if=0x0000,postflg=0x00)"));
    }

    #[test]
    fn final_machine_media_formatter_reports_recent_hle_software_interrupt_history() {
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(None, None, None).with_recent_hle_software_interrupt_state(Some(
            GbaMachineRecentHleSoftwareInterruptState::new(vec![
                emulation_gba_machine::GbaMachineRecentHleSoftwareInterruptEntry::new(ArmExecutionMode::Arm, 0x0300_00CC, 3, "VBlankIntrWait"),
                emulation_gba_machine::GbaMachineRecentHleSoftwareInterruptEntry::new(ArmExecutionMode::Thumb, 0x0300_00D0, 1, "RegisterRamReset"),
            ]),
        ));

        let formatted_line = format_final_machine_media_line(SessionId(223), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

        assert!(formatted_line.contains("hle=Arm@0x030000CC:VBlankIntrWait(x3)|Thumb@0x030000D0:RegisterRamReset"));
    }

    #[test]
    fn final_machine_media_formatter_reports_recent_hle_software_interrupt_argument_summaries() {
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(None, None, None).with_recent_hle_software_interrupt_state(Some(
            GbaMachineRecentHleSoftwareInterruptState::new(vec![
                emulation_gba_machine::GbaMachineRecentHleSoftwareInterruptEntry::new(
                    ArmExecutionMode::Thumb,
                    0x081D_A69C,
                    2,
                    "CpuSet(src=0x081DA800,dst=0x02000000,ctrl=0x04000020)",
                ),
            ]),
        ));

        let formatted_line = format_final_machine_media_line(SessionId(224), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

        assert!(formatted_line.contains("hle=Thumb@0x081DA69C:CpuSet(src=0x081DA800,dst=0x02000000,ctrl=0x04000020)(x2)"));
    }

    #[test]
    fn final_machine_media_formatter_reports_execution_diagnostic_lines() {
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(None, None, None).with_execution_diagnostic_report(Some(
            GbaMachineExecutionDiagnosticReport::new(
                "current fetch window (Thumb, current=0x081DA756):\n=> 0x081DA756: 0x1C20",
                "recent control transfer target windows:\n  Thumb target from Thumb 0x081DA7AC (current=0x081DA756):",
            )
            .with_register_snapshot_report("registers: r0=0x00000001 r1=0x00000000 cpsr=0x6000001F")
            .with_recent_data_load_report("recent data loads:\n  Thumb 0x081DA82A: load16 0x0D000000 -> 0x00000001")
            .with_recent_general_register_write_report("recent general register writes:\n  Thumb 0x081DA828: 0x0449 r1 0x00000001 -> 0x00000000")
            .with_recent_control_transfer_report("recent control transfers:\n  Thumb 0x081DA83C: 0xD0F4 -> Thumb 0x081DA828"),
        ));

        let formatted_lines =
            format_final_machine_execution_diagnostic_lines(SessionId(225), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

        assert_eq!(formatted_lines.len(), 11);
        assert_eq!(
            formatted_lines[0],
            "execution-diag session=225 console=0 registers: r0=0x00000001 r1=0x00000000 cpsr=0x6000001F"
        );
        assert_eq!(
            formatted_lines[1],
            "execution-diag session=225 console=0 current fetch window (Thumb, current=0x081DA756):"
        );
        assert_eq!(formatted_lines[2], "execution-diag session=225 console=0 => 0x081DA756: 0x1C20");
        assert_eq!(formatted_lines[3], "execution-diag session=225 console=0 recent data loads:");
        assert_eq!(
            formatted_lines[4],
            "execution-diag session=225 console=0   Thumb 0x081DA82A: load16 0x0D000000 -> 0x00000001"
        );
        assert_eq!(formatted_lines[5], "execution-diag session=225 console=0 recent general register writes:");
        assert_eq!(
            formatted_lines[6],
            "execution-diag session=225 console=0   Thumb 0x081DA828: 0x0449 r1 0x00000001 -> 0x00000000"
        );
        assert_eq!(formatted_lines[7], "execution-diag session=225 console=0 recent control transfers:");
        assert_eq!(
            formatted_lines[8],
            "execution-diag session=225 console=0   Thumb 0x081DA83C: 0xD0F4 -> Thumb 0x081DA828"
        );
        assert_eq!(
            formatted_lines[9],
            "execution-diag session=225 console=0 recent control transfer target windows:"
        );
        assert_eq!(
            formatted_lines[10],
            "execution-diag session=225 console=0   Thumb target from Thumb 0x081DA7AC (current=0x081DA756):"
        );
    }

    #[test]
    fn final_machine_media_formatter_reports_live_rtc_state() {
        let machine_load_report = load_report_for_rtc_override_cartridge();
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
            Some(machine_load_report),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:\\media\\ruby.gba".to_owned()),
        )
        .with_cartridge_hardware_snapshot(Some(
            HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(true, false, false, false, false, false, false, 0, 0, 0, false, 0, 0, 0, 0, false)
                .with_rtc_state(Some(0x40), Some([0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x00])),
        ));

        let formatted_line = format_final_machine_media_line(SessionId(217), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

        assert!(formatted_line.contains("provisioned_hardware=RtcBackedGpio"));
        assert!(formatted_line.contains("rtc-control=0x40"));
        assert!(formatted_line.contains("rtc-date=2000-01-01"));
        assert!(formatted_line.contains("rtc-weekday=6"));
        assert!(formatted_line.ends_with("provisioned_hardware=RtcBackedGpio rtc-control=0x40 rtc-date=2000-01-01 rtc-weekday=6 rtc-time=00:00:00"));
    }

    #[test]
    fn final_machine_media_formatter_normalizes_12_hour_rtc_state_to_24_hour_output() {
        let machine_load_report = load_report_for_rtc_override_cartridge();
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
            Some(machine_load_report),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:\\media\\ruby.gba".to_owned()),
        )
        .with_cartridge_hardware_snapshot(Some(
            HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(true, false, false, false, false, false, false, 0, 0, 0, false, 0, 0, 0, 0, false)
                .with_rtc_state(Some(0x00), Some([0x24, 0x12, 0x31, 0x02, 0x91, 0x59, 0x59])),
        ));

        let formatted_line = format_final_machine_media_line(SessionId(220), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

        assert!(formatted_line.contains("rtc-control=0x00"));
        assert!(formatted_line.contains("rtc-date=2024-12-31"));
        assert!(formatted_line.contains("rtc-weekday=2"));
        assert!(formatted_line.ends_with("provisioned_hardware=RtcBackedGpio rtc-control=0x00 rtc-date=2024-12-31 rtc-weekday=2 rtc-time=23:59:59"));
    }

    #[test]
    fn final_machine_media_formatter_reports_live_light_sensor_configuration() {
        let machine_load_report = load_report_for_boktai_cartridge();
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
            Some(machine_load_report),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:\\media\\boktai.gba".to_owned()),
        )
        .with_cartridge_hardware_snapshot(Some(
            HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(false, false, true, false, false, false, false, 0, 0, 0, false, 0, 0, 0, 0, false)
                .with_light_sensor_luminance_level(Some(3)),
        ));

        let formatted_line = format_final_machine_media_line(SessionId(218), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

        assert!(formatted_line.contains("provisioned_hardware=LightSensor"));
        assert!(formatted_line.contains("light-sensor-luminance=3"));
        assert!(formatted_line.ends_with("provisioned_hardware=LightSensor light-sensor-luminance=3"));
    }

    #[test]
    fn final_machine_media_formatter_reports_live_tilt_sensor_configuration() {
        let machine_load_report = load_report_for_tilt_cartridge();
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
            Some(machine_load_report),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:\\media\\tilt.gba".to_owned()),
        )
        .with_cartridge_hardware_snapshot(Some(
            HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(false, false, false, false, false, true, false, 0, 0, 0, false, 0, 0, 0, 0, false)
                .with_tilt_sensor_sample_levels(Some((0x0345, 0x0678))),
        ));

        let formatted_line = format_final_machine_media_line(SessionId(219), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

        assert!(formatted_line.contains("provisioned_hardware=TiltSensor"));
        assert!(formatted_line.contains("tilt-sensor-x-sample=0x0345"));
        assert!(formatted_line.contains("tilt-sensor-y-sample=0x0678"));
        assert!(formatted_line.ends_with("provisioned_hardware=TiltSensor tilt-sensor-x-sample=0x0345 tilt-sensor-y-sample=0x0678"));
    }

    #[test]
    fn final_machine_media_formatter_reports_live_e_reader_scan_progress() {
        let machine_load_report = load_report_for_e_reader_cartridge_with_queued_scan_cards();
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
            Some(machine_load_report),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:\\media\\ereader.gba".to_owned()),
        )
        .with_cartridge_hardware_snapshot(Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
            false, true, false, false, false, false, true, 210, 3, 14, true, 1, 1, 18, 17, false,
        )));

        let formatted_line = format_final_machine_media_line(SessionId(212), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

        assert!(formatted_line.contains("provisioned_hardware=EReader"));
        assert!(
            formatted_line
                .contains(
                    "e_reader_scan=active(x=210,y=3,height=14,current_scanline_block=loaded,remaining_scanline_blocks=17,queued_scan_cards=1,active_scan_card=1/2,served_scanline_blocks=1/18)"
                )
        );
    }

    #[test]
    fn final_machine_media_formatter_reports_idle_e_reader_scan_geometry_when_configured() {
        let machine_load_report = load_report_for_e_reader_cartridge_with_queued_scan_cards();
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
            Some(machine_load_report),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:\\media\\ereader.gba".to_owned()),
        )
        .with_cartridge_hardware_snapshot(Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
            false, true, false, false, false, false, false, 0, 0, 14, false, 0, 0, 0, 0, false,
        )));

        let formatted_line = format_final_machine_media_line(SessionId(214), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

        assert!(formatted_line.contains("e_reader_scan=idle(x=0,y=0,height=14,current_scanline_block=empty,remaining_scanline_blocks=0)"));
    }

    #[test]
    fn final_machine_media_formatter_reports_a_latched_last_scanline_block_even_after_the_pending_queue_is_empty() {
        let machine_load_report = load_report_for_e_reader_cartridge_with_queued_scan_cards();
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
            Some(machine_load_report),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:\\media\\ereader.gba".to_owned()),
        )
        .with_cartridge_hardware_snapshot(Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
            false, true, false, false, false, false, true, 0, 0, 14, true, 1, 0, 1, 0, false,
        )));

        let formatted_line = format_final_machine_media_line(SessionId(213), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

        assert!(formatted_line.contains(
            "e_reader_scan=active(x=0,y=0,height=14,current_scanline_block=loaded,remaining_scanline_blocks=0,active_scan_card=1/1,served_scanline_blocks=1/1)"
        ));
    }

    #[test]
    fn final_machine_media_formatter_reports_exhausted_active_card_progress_after_scan_data_runs_out() {
        let machine_load_report = load_report_for_e_reader_cartridge_with_queued_scan_cards();
        let machine_media_snapshot = HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
            Some(machine_load_report),
            Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
            Some("C:\\media\\ereader.gba".to_owned()),
        )
        .with_cartridge_hardware_snapshot(Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
            false, true, false, false, false, false, true, 210, 3, 14, false, 2, 0, 18, 0, false,
        )));

        let formatted_line = format_final_machine_media_line(SessionId(215), HeadlessGbaLinkedSessionFinalMachineMediaView::new(0, &machine_media_snapshot));

        assert!(
            formatted_line
                .contains(
                    "e_reader_scan=active(x=210,y=3,height=14,current_scanline_block=empty,remaining_scanline_blocks=0,active_scan_card=2/2,served_scanline_blocks=18/18)"
                )
        );
    }

    #[test]
    fn applied_program_queue_formatter_reports_the_updated_queued_e_reader_scan_card_count() {
        let machine_load_report = load_report_for_e_reader_cartridge_with_queued_scan_cards();
        let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate::new(
            4,
            0,
            false,
            2,
            machine_load_report,
            None,
            HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
            Some("C:\\media\\ereader.gba".to_owned()),
        ));

        let formatted_line = format_applied_program_update_line(SessionId(204), &applied_program_update);

        assert!(formatted_line.contains("action=queue-e-reader-scan-cards"));
        assert!(formatted_line.contains("queued-scan-cards=2"));
        assert!(formatted_line.contains("e_reader_scan_cards=2"));
        assert!(formatted_line.ends_with("cartridge-source-path=\"C:\\\\media\\\\ereader.gba\""));
    }

    #[test]
    fn applied_program_save_formatter_reports_existing_cartridge_save_reloads() {
        let machine_load_report = load_report_for_signature_backed_sram_cartridge();
        let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate::new(
            5,
            0,
            true,
            0,
            machine_load_report,
            None,
            HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
            Some("C:\\media\\save-backed.gba".to_owned()),
        ));

        let formatted_line = format_applied_program_update_line(SessionId(205), &applied_program_update);

        assert!(formatted_line.contains("action=load-cartridge-save"));
        assert!(formatted_line.contains("replaced-cartridge-save=true"));
        assert!(formatted_line.contains("queued-scan-cards=0"));
        assert!(formatted_line.ends_with("cartridge-source-path=\"C:\\\\media\\\\save-backed.gba\""));
    }

    #[test]
    fn applied_program_cartridge_state_formatter_reports_combined_save_and_scan_updates() {
        let machine_load_report = load_report_for_e_reader_cartridge_with_queued_scan_cards();
        let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate::new(
            6,
            0,
            true,
            2,
            machine_load_report,
            None,
            HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
            Some("C:\\media\\ereader.gba".to_owned()),
        ));

        let formatted_line = format_applied_program_update_line(SessionId(206), &applied_program_update);

        assert!(formatted_line.contains("action=update-cartridge-state"));
        assert!(formatted_line.contains("replaced-cartridge-save=true"));
        assert!(formatted_line.contains("queued-scan-cards=2"));
        assert!(formatted_line.contains("e_reader_scan_cards=2"));
    }

    #[test]
    fn applied_program_cartridge_state_formatter_reports_light_sensor_updates() {
        let machine_load_report = load_report_for_boktai_cartridge();
        let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(
            HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate::new(
                7,
                0,
                false,
                0,
                machine_load_report,
                None,
                HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
                Some("C:\\media\\boktai.gba".to_owned()),
            )
            .with_light_sensor_luminance_level(3),
        );

        let formatted_line = format_applied_program_update_line(SessionId(207), &applied_program_update);

        assert!(formatted_line.contains("action=set-light-sensor-luminance"));
        assert!(formatted_line.contains("light-sensor-luminance=3"));
        assert!(formatted_line.ends_with("cartridge-source-path=\"C:\\\\media\\\\boktai.gba\""));
    }

    #[test]
    fn applied_program_cartridge_state_formatter_reports_e_reader_scan_control_updates() {
        let machine_load_report = load_report_for_e_reader_cartridge_with_queued_scan_cards();
        let applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdate::from(
            HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate::new(
                8,
                0,
                false,
                0,
                machine_load_report,
                Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
                    false, true, false, false, false, false, true, 210, 3, 14, true, 1, 1, 18, 17, false,
                )),
                HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
                Some("C:\\media\\ereader.gba".to_owned()),
            )
            .with_e_reader_scan_enabled(true)
            .with_e_reader_scan_height(14),
        );

        let formatted_line = format_applied_program_update_line(SessionId(208), &applied_program_update);

        assert!(formatted_line.contains("action=update-cartridge-state"));
        assert!(formatted_line.contains("e-reader-scan-enabled=true"));
        assert!(formatted_line.contains("e-reader-scan-height=14"));
        assert!(formatted_line.contains("cartridge-source-path=\"C:\\\\media\\\\ereader.gba\""));
        assert!(
            formatted_line
                .contains(
                    "e_reader_scan=active(x=210,y=3,height=14,current_scanline_block=loaded,remaining_scanline_blocks=17,queued_scan_cards=1,active_scan_card=1/2,served_scanline_blocks=1/18)"
                )
        );
    }

    fn load_report_for_signatureless_cartridge_seeded_with_save_bytes() -> GbaProgramLoadReport {
        let cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
        let cartridge_save_bytes = vec![0xFF; 0x0000_0200];

        let (_machine, load_report) = GbaProgramLoader::load_machine(
            GbaProgramLoadRequest::new()
                .with_cartridge_rom_bytes(&cartridge_rom_bytes)
                .with_cartridge_save_bytes(&cartridge_save_bytes),
        )
        .unwrap();

        load_report
    }

    fn load_report_for_signature_backed_sram_cartridge() -> GbaProgramLoadReport {
        let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
        cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");

        let (_machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();

        load_report
    }

    fn load_report_for_e_reader_cartridge_with_queued_scan_cards() -> GbaProgramLoadReport {
        let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
        cartridge_rom_bytes[0x00AC..0x00B0].copy_from_slice(b"PSAE");
        let first_scan_card_bytes = [0x12, 0x34, 0x56];
        let second_scan_card_bytes = [0x78, 0x9A];
        let queued_scan_card_bytes = [&first_scan_card_bytes[..], &second_scan_card_bytes[..]];

        let (_machine, load_report) = GbaProgramLoader::load_machine(
            GbaProgramLoadRequest::new()
                .with_cartridge_rom_bytes(&cartridge_rom_bytes)
                .with_queued_e_reader_scan_card_bytes(&queued_scan_card_bytes),
        )
        .unwrap();

        load_report
    }

    fn load_report_for_boktai_cartridge() -> GbaProgramLoadReport {
        let cartridge_rom_bytes = build_boktai_test_cartridge_rom(0x0002_0000);

        let (_machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();

        load_report
    }

    fn load_report_for_rtc_override_cartridge() -> GbaProgramLoadReport {
        let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"AXVE");

        let (_machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();

        load_report
    }

    fn load_report_for_mixed_rumble_and_gyro_cartridge() -> GbaProgramLoadReport {
        let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"RZWE");

        let (_machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();

        load_report
    }

    fn load_report_for_tilt_cartridge() -> GbaProgramLoadReport {
        let cartridge_rom_bytes = build_test_cartridge_rom_with_game_code(0x0002_0000, *b"KYGE");

        let (_machine, load_report) = GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes)).unwrap();

        load_report
    }
}
