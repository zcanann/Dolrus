use common_errors::DolrusError;
use emulation_session_types::SessionId;

use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles;
use crate::headless_gba_linked_session_cartridge_save_writeback_script::{
    HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
};
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
use crate::headless_gba_linked_session_program_update_script::{HeadlessGbaLinkedSessionProgramUpdateScript, HeadlessGbaLinkedSessionProgramUpdateStep};

pub(crate) fn validate_configured_writebacks_against_media_timeline(
    machine_count: usize,
    owned_program_load_requests: &[Option<HeadlessOwnedGbaProgramLoadRequest>],
    program_update_script: &HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_files: &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
    cartridge_save_writeback_script: &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
) -> Result<(), DolrusError> {
    if !cartridge_save_writeback_files.has_writeback_file_paths() && !cartridge_save_writeback_script.has_writeback_steps() {
        return Ok(());
    }

    let mut linked_session_driver =
        HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(SessionId(0), machine_count, owned_program_load_requests)?;
    let mut next_program_update_step_index = 0;

    for writeback_step in cartridge_save_writeback_script.writeback_steps() {
        while let Some(program_update_step) = program_update_script
            .program_update_steps()
            .get(next_program_update_step_index)
        {
            if program_update_step.session_step_index() >= writeback_step.session_step_index() {
                break;
            }

            apply_program_update_step(&mut linked_session_driver, program_update_step)?;
            next_program_update_step_index = next_program_update_step_index
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("app-headless program update validation step index overflowed"))?;
        }

        ensure_step_writeback_has_save_bytes(&linked_session_driver, writeback_step)?;
    }

    while let Some(program_update_step) = program_update_script
        .program_update_steps()
        .get(next_program_update_step_index)
    {
        apply_program_update_step(&mut linked_session_driver, program_update_step)?;
        next_program_update_step_index = next_program_update_step_index
            .checked_add(1)
            .ok_or_else(|| DolrusError::new("app-headless program update validation step index overflowed"))?;
    }

    let Some(highest_configured_console_index) = cartridge_save_writeback_files.highest_configured_console_index() else {
        return Ok(());
    };

    for console_index in 0..=highest_configured_console_index {
        if cartridge_save_writeback_files
            .output_file_path_for_console(console_index)
            .is_none()
        {
            continue;
        }

        ensure_final_writeback_has_save_bytes(&linked_session_driver, console_index)?;
    }

    Ok(())
}

fn apply_program_update_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_update_step: &HeadlessGbaLinkedSessionProgramUpdateStep,
) -> Result<(), DolrusError> {
    match program_update_step {
        HeadlessGbaLinkedSessionProgramUpdateStep::Load(program_load_step) => {
            linked_session_driver.load_machine_program_with_provenance(
                program_load_step.console_index(),
                program_load_step.load_request().as_program_load_request(),
                program_load_step.load_request().provenance(),
                program_load_step.load_request().cartridge_rom_source_path(),
            )?;
        }
        HeadlessGbaLinkedSessionProgramUpdateStep::UpdateCartridgeState(program_update_cartridge_state_step) => {
            let queued_scan_card_bytes = program_update_cartridge_state_step
                .queued_e_reader_scan_card_bytes()
                .iter()
                .map(Vec::as_slice)
                .collect::<Vec<_>>();
            linked_session_driver.update_machine_cartridge_state(
                program_update_cartridge_state_step.console_index(),
                program_update_cartridge_state_step.cartridge_save_bytes(),
                &queued_scan_card_bytes,
            )?;
        }
        HeadlessGbaLinkedSessionProgramUpdateStep::Clear(program_clear_step) => {
            linked_session_driver.clear_machine_program(program_clear_step.console_index())?;
        }
    }

    Ok(())
}

fn ensure_step_writeback_has_save_bytes(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    writeback_step: &HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
) -> Result<(), DolrusError> {
    let console_index = writeback_step.console_index();
    let session_step_index = writeback_step.session_step_index();

    if linked_session_driver
        .cartridge_save_bytes(console_index)?
        .is_some()
    {
        return Ok(());
    }

    Err(DolrusError::new(format!(
        "app-headless expected cartridge save bytes for GBA console {console_index} at session step {session_step_index} when --cartridge-save-output-file-step was configured"
    )))
}

fn ensure_final_writeback_has_save_bytes(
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

#[cfg(test)]
mod tests {
    use super::validate_configured_writebacks_against_media_timeline;
    use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles;
    use crate::headless_gba_linked_session_cartridge_save_writeback_script::{
        HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
    };
    use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
    use crate::headless_gba_linked_session_program_update_script::{
        HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep, HeadlessGbaLinkedSessionProgramUpdateScript,
    };
    use crate::headless_gba_test_media::build_test_cartridge_rom;

    #[test]
    fn validate_writebacks_rejects_final_exports_for_cartridges_without_save_storage() {
        std::thread::Builder::new()
            .name("app-headless-writeback-validation-no-save-final-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let validation_error = validate_configured_writebacks_against_media_timeline(
                    1,
                    &[Some(
                        HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000)),
                    )],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default()
                        .with_cartridge_save_output_file_path(0, "C:/captures/final.sav")
                        .unwrap(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                )
                .unwrap_err();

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
    fn validate_writebacks_rejects_step_exports_before_same_step_save_updates_enable_signatureless_carts() {
        std::thread::Builder::new()
            .name("app-headless-writeback-validation-no-save-step-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let validation_error = validate_configured_writebacks_against_media_timeline(
                    1,
                    &[Some(
                        HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000)),
                    )],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default()
                        .with_program_update_step(
                            HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, Some(vec![0xFF; 0x0000_0200]), Vec::new()).into(),
                        )
                        .unwrap(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default()
                        .with_writeback_step(HeadlessGbaLinkedSessionCartridgeSaveWritebackStep::new(0, 0, "C:/captures/before-seed.sav"))
                        .unwrap(),
                )
                .unwrap_err();

                assert_eq!(
                    validation_error.message(),
                    "app-headless expected cartridge save bytes for GBA console 0 at session step 0 when --cartridge-save-output-file-step was configured"
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn validate_writebacks_accepts_final_exports_after_save_updates_enable_signatureless_carts() {
        std::thread::Builder::new()
            .name("app-headless-writeback-validation-seeded-final-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                validate_configured_writebacks_against_media_timeline(
                    1,
                    &[Some(
                        HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000)),
                    )],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default()
                        .with_program_update_step(
                            HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, Some(vec![0xFF; 0x0000_0200]), Vec::new()).into(),
                        )
                        .unwrap(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default()
                        .with_cartridge_save_output_file_path(0, "C:/captures/final.sav")
                        .unwrap(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                )
                .unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
