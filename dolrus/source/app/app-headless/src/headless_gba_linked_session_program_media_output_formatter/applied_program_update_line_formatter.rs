use emulation_session_types::SessionId;

use super::machine_media_field_formatter::{
    format_machine_cartridge_hardware_fragment, format_machine_cartridge_hardware_fragment_with_prefix, format_optional_cartridge_rom_source_path_field,
    format_optional_cartridge_rom_source_path_field_with_prefix, format_optional_program_load_report_fields,
    format_optional_program_load_report_fields_with_prefix, format_optional_program_media_provenance_field,
    format_optional_program_media_provenance_field_with_prefix, format_program_load_report_fields,
};
use crate::headless_gba_linked_session_applied_program_update::{
    HeadlessGbaLinkedSessionAppliedProgramClearUpdate, HeadlessGbaLinkedSessionAppliedProgramLoadUpdate, HeadlessGbaLinkedSessionAppliedProgramUpdate,
    HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate,
};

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
        format_machine_cartridge_hardware_fragment_with_prefix("cleared-", applied_program_clear_update.cleared_machine_cartridge_hardware_snapshot()),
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
