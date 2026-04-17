use emulation_gba_loader::GbaProgramLoadReport;
use emulation_session_types::SessionId;

use super::machine_media_field_formatter::{
    format_final_machine_display_fragment, format_final_machine_recent_hle_software_interrupt_fragment, format_final_machine_runtime_fragment,
    format_final_machine_serial_fragment, format_machine_cartridge_hardware_fragment, format_optional_cartridge_rom_source_path_field,
    format_optional_program_load_report_fields, format_optional_program_media_provenance_field, format_program_load_report_fields,
};
use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackReport;
use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;
use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionFinalMachineMediaView;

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
        "final-media session={} console={} kind=GameBoyAdvance {} {} {}{}{}{}{}{}",
        session_id.0,
        final_machine_media_view.console_index(),
        format_optional_program_load_report_fields(final_machine_media_view.machine_load_report()),
        format_optional_program_media_provenance_field(final_machine_media_view.machine_media_provenance()),
        format_optional_cartridge_rom_source_path_field(final_machine_media_view.cartridge_rom_source_path()),
        format_final_machine_display_fragment(final_machine_media_view.machine_display_state()),
        format_final_machine_runtime_fragment(final_machine_media_view.machine_runtime_state()),
        format_final_machine_serial_fragment(final_machine_media_view.machine_serial_port_snapshot()),
        format_final_machine_recent_hle_software_interrupt_fragment(final_machine_media_view.machine_recent_hle_software_interrupt_state()),
        format_machine_cartridge_hardware_fragment(final_machine_media_view.machine_cartridge_hardware_snapshot()),
    )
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
