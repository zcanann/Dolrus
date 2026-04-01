use common_errors::DolrusError;
use emulation_gba_loader::GbaProgramLoadReport;

use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep;

pub(crate) fn apply_program_update_cartridge_state_step_to_driver(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_update_cartridge_state_step: &HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep,
) -> Result<Option<GbaProgramLoadReport>, DolrusError> {
    let refreshed_load_report = if program_update_cartridge_state_step.has_cartridge_media_updates() {
        let queued_scan_card_bytes = program_update_cartridge_state_step
            .queued_e_reader_scan_card_bytes()
            .iter()
            .map(Vec::as_slice)
            .collect::<Vec<_>>();
        Some(linked_session_driver.update_machine_cartridge_state(
            program_update_cartridge_state_step.console_index(),
            program_update_cartridge_state_step.cartridge_save_bytes(),
            &queued_scan_card_bytes,
        )?)
    } else {
        None
    };

    apply_program_update_cartridge_hardware_step_to_driver(linked_session_driver, program_update_cartridge_state_step)?;

    Ok(refreshed_load_report)
}

pub(crate) fn apply_program_update_cartridge_hardware_step_to_driver(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_update_cartridge_state_step: &HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep,
) -> Result<(), DolrusError> {
    let console_index = program_update_cartridge_state_step.console_index();

    if let Some(light_sensor_luminance_level) = program_update_cartridge_state_step.light_sensor_luminance_level() {
        linked_session_driver.set_machine_cartridge_light_sensor_luminance_level(console_index, light_sensor_luminance_level)?;
    }
    if let Some(gyro_sensor_sample) = program_update_cartridge_state_step.gyro_sensor_sample() {
        linked_session_driver.set_machine_cartridge_gyro_sensor_sample(console_index, gyro_sensor_sample)?;
    }
    if let Some((x_sample, y_sample)) = program_update_cartridge_state_step.tilt_sensor_sample_levels() {
        linked_session_driver.set_machine_cartridge_tilt_sensor_sample_levels(console_index, x_sample, y_sample)?;
    }
    if let Some(scan_height) = program_update_cartridge_state_step.e_reader_scan_height() {
        linked_session_driver.set_machine_cartridge_e_reader_scan_height(console_index, scan_height)?;
    }
    if let Some(scan_enabled) = program_update_cartridge_state_step.e_reader_scan_enabled() {
        linked_session_driver.set_machine_cartridge_e_reader_scan_enabled(console_index, scan_enabled)?;
    }
    if program_update_cartridge_state_step.advances_e_reader_scanline() {
        linked_session_driver.advance_machine_cartridge_e_reader_scanline(console_index)?;
    }
    if program_update_cartridge_state_step.resets_e_reader() {
        linked_session_driver.reset_machine_cartridge_e_reader(console_index)?;
    }

    Ok(())
}
