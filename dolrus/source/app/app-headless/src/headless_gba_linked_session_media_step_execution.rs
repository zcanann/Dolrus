use common_errors::DolrusError;

use crate::headless_gba_linked_session_applied_program_update::{
    HeadlessGbaLinkedSessionAppliedProgramClearUpdate, HeadlessGbaLinkedSessionAppliedProgramLoadUpdate, HeadlessGbaLinkedSessionAppliedProgramUpdate,
    HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate,
};
use crate::headless_gba_linked_session_cartridge_save_writeback_capture::HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback;
use crate::headless_gba_linked_session_cartridge_save_writeback_script::HeadlessGbaLinkedSessionCartridgeSaveWritebackStep;
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_machine_media_collection::collect_machine_media_snapshot;
use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;
use crate::headless_gba_linked_session_program_update_execution::apply_program_update_cartridge_state_step_to_driver;
use crate::headless_gba_linked_session_program_update_script::{
    HeadlessGbaLinkedSessionProgramLoadStep, HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep, HeadlessGbaLinkedSessionProgramUpdateStep,
};

pub(crate) fn capture_cartridge_save_writeback_for_step(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    writeback_step: &HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
) -> Result<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback, DolrusError> {
    let console_index = writeback_step.console_index();
    let session_step_index = writeback_step.session_step_index();
    let cartridge_save_bytes = step_writeback_cartridge_save_bytes(linked_session_driver, writeback_step)?;
    let machine_media_snapshot = collect_machine_media_snapshot(linked_session_driver, console_index)?;
    machine_media_snapshot.machine_media_provenance().ok_or_else(|| {
        DolrusError::new(format!(
            "app-headless expected current media provenance for GBA console {console_index} at session step {session_step_index} when --cartridge-save-output-file-step was configured"
        ))
    })?;

    Ok(HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback::new(
        console_index,
        session_step_index,
        machine_media_snapshot,
        writeback_step.output_file_path().to_owned(),
        cartridge_save_bytes,
    ))
}

pub(crate) fn ensure_step_writeback_has_save_bytes(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    writeback_step: &HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
) -> Result<(), DolrusError> {
    step_writeback_cartridge_save_bytes(linked_session_driver, writeback_step).map(|_| ())
}

pub(crate) fn ensure_final_writeback_has_save_bytes(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    console_index: usize,
) -> Result<(), DolrusError> {
    if linked_session_driver
        .cartridge_save_bytes(console_index)?
        .is_some()
    {
        return Ok(());
    }

    Err(DolrusError::new(format!(
        "app-headless expected cartridge save bytes for GBA console {console_index} when --cartridge-save-output-file was configured"
    )))
}

pub(crate) fn apply_program_update_step_to_driver(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_update_step: &HeadlessGbaLinkedSessionProgramUpdateStep,
) -> Result<HeadlessGbaLinkedSessionAppliedProgramUpdate, DolrusError> {
    match program_update_step {
        HeadlessGbaLinkedSessionProgramUpdateStep::Load(program_load_step) => apply_program_load_step_to_driver(linked_session_driver, program_load_step),
        HeadlessGbaLinkedSessionProgramUpdateStep::UpdateCartridgeState(program_update_cartridge_state_step) => {
            apply_program_update_cartridge_state_step_with_report(linked_session_driver, program_update_cartridge_state_step)
        }
        HeadlessGbaLinkedSessionProgramUpdateStep::Clear(program_clear_step) => {
            let cleared_machine_media_snapshot = collect_machine_media_snapshot(linked_session_driver, program_clear_step.console_index())?;
            linked_session_driver
                .clear_machine_program(program_clear_step.console_index())
                .map_err(|error| {
                    map_program_replacement_step_error(
                        error,
                        "--clear-program-step",
                        program_clear_step.console_index(),
                        program_clear_step.session_step_index(),
                    )
                })?;
            Ok(HeadlessGbaLinkedSessionAppliedProgramClearUpdate::new(
                program_clear_step.session_step_index(),
                program_clear_step.console_index(),
                cleared_machine_media_snapshot,
                collect_machine_media_snapshot(linked_session_driver, program_clear_step.console_index())?,
            )
            .into())
        }
    }
}

fn step_writeback_cartridge_save_bytes(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    writeback_step: &HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
) -> Result<Vec<u8>, DolrusError> {
    let console_index = writeback_step.console_index();
    let session_step_index = writeback_step.session_step_index();

    linked_session_driver.cartridge_save_bytes(console_index)?.ok_or_else(|| {
        DolrusError::new(format!(
            "app-headless expected cartridge save bytes for GBA console {console_index} at session step {session_step_index} when --cartridge-save-output-file-step was configured"
        ))
    })
}

fn apply_program_load_step_to_driver(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_load_step: &HeadlessGbaLinkedSessionProgramLoadStep,
) -> Result<HeadlessGbaLinkedSessionAppliedProgramUpdate, DolrusError> {
    let console_index = program_load_step.console_index();
    let replaced_machine_media_snapshot = collect_machine_media_snapshot(linked_session_driver, console_index)?;
    let load_report = linked_session_driver
        .load_machine_program_with_provenance(
            console_index,
            program_load_step.load_request().as_program_load_request(),
            program_load_step.load_request().provenance(),
            program_load_step.load_request().cartridge_rom_source_path(),
        )
        .map_err(|error| {
            map_program_replacement_step_error(
                error,
                "the step-scoped program media update",
                program_load_step.console_index(),
                program_load_step.session_step_index(),
            )
        })?;
    let machine_cartridge_hardware_snapshot = linked_session_driver
        .linked_session()
        .machine(console_index)?
        .cartridge_hardware_state()?;

    Ok(HeadlessGbaLinkedSessionAppliedProgramLoadUpdate::new(
        program_load_step.session_step_index(),
        console_index,
        replaced_machine_media_snapshot,
        load_report,
        machine_cartridge_hardware_snapshot,
        program_load_step.load_request().provenance(),
        program_load_step
            .load_request()
            .cartridge_rom_source_path()
            .map(ToOwned::to_owned),
    )
    .into())
}

fn apply_program_update_cartridge_state_step_with_report(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_update_cartridge_state_step: &HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep,
) -> Result<HeadlessGbaLinkedSessionAppliedProgramUpdate, DolrusError> {
    let console_index = program_update_cartridge_state_step.console_index();
    let session_step_index = program_update_cartridge_state_step.session_step_index();
    let mut machine_load_report = if program_update_cartridge_state_step.has_cartridge_media_updates() {
        apply_program_update_cartridge_state_step_to_driver(linked_session_driver, program_update_cartridge_state_step)
            .map_err(|error| {
                map_program_replacement_step_error(
                    error,
                    owner_step_label_for_program_update_cartridge_state_step(program_update_cartridge_state_step),
                    console_index,
                    session_step_index,
                )
            })?
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "app-headless expected GBA console {console_index} cartridge-state execution to refresh its load report at session step {session_step_index}"
                ))
            })?
    } else {
        linked_session_driver
            .current_machine_load_report(console_index)?
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "app-headless expected GBA console {console_index} to already have loaded program media before session step {session_step_index} when a step-scoped cartridge hardware update was configured"
                ))
            })?
    };
    if !program_update_cartridge_state_step.has_cartridge_media_updates() {
        apply_program_update_cartridge_state_step_to_driver(linked_session_driver, program_update_cartridge_state_step)?;
    }

    if program_update_cartridge_state_step.has_cartridge_hardware_updates() {
        machine_load_report = linked_session_driver
            .current_machine_load_report(console_index)?
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "app-headless expected GBA console {console_index} to preserve its load report after applying a step-scoped cartridge hardware update"
                ))
            })?;
    }

    let machine_media_provenance = linked_session_driver
        .machine_media_provenance(console_index)?
        .ok_or_else(|| {
            DolrusError::new(format!(
                "app-headless expected GBA console {console_index} to preserve media provenance after updating cartridge state"
            ))
        })?;

    Ok(build_applied_program_update_cartridge_state(
        linked_session_driver,
        program_update_cartridge_state_step,
        machine_load_report,
        machine_media_provenance,
    )?
    .into())
}

fn build_applied_program_update_cartridge_state(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    program_update_cartridge_state_step: &HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep,
    machine_load_report: emulation_gba_loader::GbaProgramLoadReport,
    machine_media_provenance: HeadlessGbaLinkedSessionProgramMediaProvenance,
) -> Result<HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate, DolrusError> {
    let console_index = program_update_cartridge_state_step.console_index();
    let machine_cartridge_hardware_snapshot = linked_session_driver
        .linked_session()
        .machine(console_index)?
        .cartridge_hardware_state()?;
    let mut applied_program_update = HeadlessGbaLinkedSessionAppliedProgramUpdateCartridgeStateUpdate::new(
        program_update_cartridge_state_step.session_step_index(),
        console_index,
        program_update_cartridge_state_step
            .cartridge_save_bytes()
            .is_some(),
        program_update_cartridge_state_step
            .queued_e_reader_scan_card_bytes()
            .len(),
        machine_load_report,
        machine_cartridge_hardware_snapshot,
        machine_media_provenance,
        linked_session_driver
            .machine_cartridge_rom_source_path(console_index)?
            .map(ToOwned::to_owned),
    );
    if let Some(light_sensor_luminance_level) = program_update_cartridge_state_step.light_sensor_luminance_level() {
        applied_program_update = applied_program_update.with_light_sensor_luminance_level(light_sensor_luminance_level);
    }
    if let Some(gyro_sensor_sample) = program_update_cartridge_state_step.gyro_sensor_sample() {
        applied_program_update = applied_program_update.with_gyro_sensor_sample(gyro_sensor_sample);
    }
    if let Some((x_sample, y_sample)) = program_update_cartridge_state_step.tilt_sensor_sample_levels() {
        applied_program_update = applied_program_update.with_tilt_sensor_sample_levels(x_sample, y_sample);
    }
    if let Some(scan_height) = program_update_cartridge_state_step.e_reader_scan_height() {
        applied_program_update = applied_program_update.with_e_reader_scan_height(scan_height);
    }
    if let Some(scan_enabled) = program_update_cartridge_state_step.e_reader_scan_enabled() {
        applied_program_update = applied_program_update.with_e_reader_scan_enabled(scan_enabled);
    }
    if program_update_cartridge_state_step.advances_e_reader_scanline() {
        applied_program_update = applied_program_update.with_e_reader_scanline_advance();
    }
    if program_update_cartridge_state_step.resets_e_reader() {
        applied_program_update = applied_program_update.with_e_reader_reset();
    }

    Ok(applied_program_update)
}

fn map_program_replacement_step_error(
    error: DolrusError,
    owner_step_label: &str,
    console_index: usize,
    session_step_index: usize,
) -> DolrusError {
    let is_program_replacement_error = error
        .message()
        .starts_with("gba linked session cannot replace machine ");
    let is_active_transfer_tracking_error = error
        .message()
        .contains("active linked transfer while refreshing session-owned transfer tracking");

    if !is_program_replacement_error && !is_active_transfer_tracking_error {
        return error;
    }

    if error.message().contains("active linked serial transfer") || is_active_transfer_tracking_error {
        return DolrusError::new(format!(
            "app-headless cannot apply {owner_step_label} for GBA console {console_index} at session step {session_step_index} in a direct driver run while an attached console remains in an active linked serial transfer"
        ));
    }

    if error.message().contains("blocked on pending JoyBus host work") {
        return DolrusError::new(format!(
            "app-headless cannot apply {owner_step_label} for GBA console {console_index} at session step {session_step_index} in a direct driver run while pending JoyBus host work remains blocked on an attached console"
        ));
    }

    error
}

fn owner_step_label_for_program_update_cartridge_state_step(
    program_update_cartridge_state_step: &HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep
) -> &'static str {
    let updates_cartridge_save = program_update_cartridge_state_step
        .cartridge_save_bytes()
        .is_some();
    let queues_scan_cards = !program_update_cartridge_state_step
        .queued_e_reader_scan_card_bytes()
        .is_empty();

    match (updates_cartridge_save, queues_scan_cards) {
        (true, true) => "the step-scoped cartridge state update",
        (true, false) => "--cartridge-save-file-step",
        (false, true) => "--e-reader-scan-card-file-step",
        (false, false) => "the step-scoped cartridge state update",
    }
}

#[cfg(test)]
mod tests {
    use emulation_session_types::SessionId;

    use super::{apply_program_update_step_to_driver, capture_cartridge_save_writeback_for_step, ensure_final_writeback_has_save_bytes};
    use crate::headless_gba_linked_session_cartridge_save_writeback_script::HeadlessGbaLinkedSessionCartridgeSaveWritebackStep;
    use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
    use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
    use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;
    use crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep;
    use crate::headless_gba_test_media::build_test_cartridge_rom;

    #[test]
    fn capture_cartridge_save_writeback_for_step_preserves_current_media_context() {
        std::thread::Builder::new()
            .name("app-headless-media-step-execution-writeback-capture-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let mut linked_session_driver = HeadlessGbaLinkedSessionDriver::new(SessionId(0), 1).unwrap();
                let mut cartridge_rom_bytes = build_test_cartridge_rom(0x0002_0000);
                let cartridge_save_bytes = vec![0xA5; 0x0000_8000];

                cartridge_rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");
                linked_session_driver
                    .load_machine_program_with_provenance(
                        0,
                        HeadlessOwnedGbaProgramLoadRequest::new()
                            .with_cartridge_rom_bytes(cartridge_rom_bytes)
                            .with_cartridge_save_bytes(cartridge_save_bytes.clone())
                            .with_cartridge_rom_source_path("C:/roms/test.gba")
                            .as_program_load_request(),
                        HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
                        Some("C:/roms/test.gba"),
                    )
                    .unwrap();

                let writeback = capture_cartridge_save_writeback_for_step(
                    &linked_session_driver,
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(0, 2, "C:/captures/step-2.sav"),
                )
                .unwrap();
                let machine_media_snapshot = writeback.machine_media_snapshot();

                assert_eq!(writeback.console_index(), 0);
                assert_eq!(writeback.session_step_index(), 2);
                assert_eq!(
                    machine_media_snapshot.machine_media_provenance(),
                    Some(HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided)
                );
                assert!(machine_media_snapshot.machine_load_report().is_some());
                assert_eq!(machine_media_snapshot.cartridge_rom_source_path(), Some("C:/roms/test.gba"));
                assert!(
                    machine_media_snapshot
                        .machine_cartridge_hardware_snapshot()
                        .is_none()
                );
                assert_eq!(writeback.output_file_path(), "C:/captures/step-2.sav");
                assert_eq!(writeback.save_bytes(), cartridge_save_bytes.as_slice());
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn ensure_final_writeback_has_save_bytes_rejects_cartridges_without_save_storage() {
        std::thread::Builder::new()
            .name("app-headless-media-step-execution-final-writeback-validation-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let mut linked_session_driver = HeadlessGbaLinkedSessionDriver::new(SessionId(0), 1).unwrap();

                linked_session_driver
                    .load_machine_program_with_provenance(
                        0,
                        HeadlessOwnedGbaProgramLoadRequest::new()
                            .with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000))
                            .as_program_load_request(),
                        HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
                        Some("C:/roms/test.gba"),
                    )
                    .unwrap();

                let validation_error = ensure_final_writeback_has_save_bytes(&linked_session_driver, 0).unwrap_err();

                assert_eq!(
                    validation_error.message(),
                    "app-headless expected cartridge save bytes for GBA console 0 when --cartridge-save-output-file was configured"
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn apply_program_update_step_to_driver_maps_pending_host_work_for_cartridge_save_steps() {
        std::thread::Builder::new()
            .name("app-headless-media-step-execution-program-update-error-mapping-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let session_id = SessionId(0);
                let mut linked_session_driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
                    session_id,
                    2,
                    &[
                        None,
                        Some(HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000))),
                    ],
                )
                .unwrap();

                linked_session_driver
                    .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
                    .unwrap();

                let application_error = apply_program_update_step_to_driver(
                    &mut linked_session_driver,
                    &HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(1, 0, Some(vec![0xA5; 0x0000_0200]), Vec::new()).into(),
                )
                .unwrap_err();

                assert_eq!(
                    application_error.message(),
                    "app-headless cannot apply --cartridge-save-file-step for GBA console 1 at session step 0 in a direct driver run while pending JoyBus host work remains blocked on an attached console"
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
