use common_errors::DolrusError;
use emulation_gba_loader::GbaProgramLoader;
use emulation_session_types::SessionId;

use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles;
use crate::headless_gba_linked_session_cartridge_save_writeback_script::{
    HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
};
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
use crate::headless_gba_linked_session_program_update_script::{
    HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep, HeadlessGbaLinkedSessionProgramUpdateScript, HeadlessGbaLinkedSessionProgramUpdateStep,
};

pub(crate) fn validate_configured_media_timeline(
    machine_count: usize,
    owned_program_load_requests: &[Option<HeadlessOwnedGbaProgramLoadRequest>],
    program_update_script: &HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_files: &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles,
    cartridge_save_writeback_script: &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
) -> Result<(), DolrusError> {
    if !media_timeline_requires_validation(owned_program_load_requests, program_update_script)
        && !cartridge_save_writeback_files.has_writeback_file_paths()
        && !cartridge_save_writeback_script.has_writeback_steps()
    {
        return Ok(());
    }

    let mut linked_session_driver = HeadlessGbaLinkedSessionDriver::new(SessionId(0), machine_count)?;
    for (console_index, owned_program_load_request) in owned_program_load_requests.iter().enumerate() {
        let Some(owned_program_load_request) = owned_program_load_request else {
            continue;
        };

        validate_initial_load_scan_cards(console_index, owned_program_load_request)?;
        linked_session_driver.load_machine_program_with_provenance(
            console_index,
            owned_program_load_request.as_program_load_request(),
            owned_program_load_request.provenance(),
            owned_program_load_request.cartridge_rom_source_path(),
        )?;
    }

    let mut next_program_update_step_index = 0;

    for writeback_step in cartridge_save_writeback_script.writeback_steps() {
        while let Some(program_update_step) = program_update_script
            .program_update_steps()
            .get(next_program_update_step_index)
        {
            if program_update_step.session_step_index() >= writeback_step.session_step_index() {
                break;
            }

            validate_program_update_step_scan_cards(&linked_session_driver, program_update_step)?;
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
        validate_program_update_step_scan_cards(&linked_session_driver, program_update_step)?;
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

fn media_timeline_requires_validation(
    owned_program_load_requests: &[Option<HeadlessOwnedGbaProgramLoadRequest>],
    program_update_script: &HeadlessGbaLinkedSessionProgramUpdateScript,
) -> bool {
    owned_program_load_requests
        .iter()
        .flatten()
        .any(load_request_has_scan_cards)
        || program_update_script
            .program_update_steps()
            .iter()
            .any(program_update_step_has_scan_cards)
}

fn load_request_has_scan_cards(owned_program_load_request: &HeadlessOwnedGbaProgramLoadRequest) -> bool {
    !owned_program_load_request
        .as_program_load_request()
        .queued_e_reader_scan_card_bytes()
        .is_empty()
}

fn program_update_step_has_scan_cards(program_update_step: &HeadlessGbaLinkedSessionProgramUpdateStep) -> bool {
    match program_update_step {
        HeadlessGbaLinkedSessionProgramUpdateStep::Load(program_load_step) => load_request_has_scan_cards(program_load_step.load_request()),
        HeadlessGbaLinkedSessionProgramUpdateStep::UpdateCartridgeState(program_update_cartridge_state_step) => !program_update_cartridge_state_step
            .queued_e_reader_scan_card_bytes()
            .is_empty(),
        HeadlessGbaLinkedSessionProgramUpdateStep::Clear(_) => false,
    }
}

fn validate_initial_load_scan_cards(
    console_index: usize,
    owned_program_load_request: &HeadlessOwnedGbaProgramLoadRequest,
) -> Result<(), DolrusError> {
    validate_load_request_scan_cards(console_index, None, owned_program_load_request, "--e-reader-scan-card-file")
}

fn validate_program_update_step_scan_cards(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    program_update_step: &HeadlessGbaLinkedSessionProgramUpdateStep,
) -> Result<(), DolrusError> {
    match program_update_step {
        HeadlessGbaLinkedSessionProgramUpdateStep::Load(program_load_step) => validate_load_request_scan_cards(
            program_load_step.console_index(),
            Some(program_load_step.session_step_index()),
            program_load_step.load_request(),
            "--e-reader-scan-card-file-step",
        ),
        HeadlessGbaLinkedSessionProgramUpdateStep::UpdateCartridgeState(program_update_cartridge_state_step) => {
            validate_existing_cartridge_scan_cards(linked_session_driver, program_update_cartridge_state_step)
        }
        HeadlessGbaLinkedSessionProgramUpdateStep::Clear(_) => Ok(()),
    }
}

fn validate_load_request_scan_cards(
    console_index: usize,
    session_step_index: Option<usize>,
    owned_program_load_request: &HeadlessOwnedGbaProgramLoadRequest,
    flag_name: &str,
) -> Result<(), DolrusError> {
    if !load_request_has_scan_cards(owned_program_load_request) {
        return Ok(());
    }

    let load_request_without_scan_cards = owned_program_load_request
        .clone()
        .with_queued_e_reader_scan_card_bytes(Vec::new());
    let (_machine, load_report) = GbaProgramLoader::load_machine(load_request_without_scan_cards.as_program_load_request())?;
    let has_provisioned_e_reader = load_report
        .cartridge_metadata()
        .is_some_and(|cartridge_metadata| cartridge_metadata.provisioned_e_reader());
    if has_provisioned_e_reader {
        return Ok(());
    }

    Err(DolrusError::new(match session_step_index {
        Some(session_step_index) => format!(
            "app-headless expected GBA console {console_index} to load a cartridge with provisioned e-reader hardware at session step {session_step_index} when {flag_name} was configured"
        ),
        None => {
            format!("app-headless expected GBA console {console_index} to load a cartridge with provisioned e-reader hardware when {flag_name} was configured")
        }
    }))
}

fn validate_existing_cartridge_scan_cards(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    program_update_cartridge_state_step: &HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep,
) -> Result<(), DolrusError> {
    if program_update_cartridge_state_step
        .queued_e_reader_scan_card_bytes()
        .is_empty()
    {
        return Ok(());
    }

    let console_index = program_update_cartridge_state_step.console_index();
    let session_step_index = program_update_cartridge_state_step.session_step_index();
    let has_provisioned_e_reader = linked_session_driver
        .machine_load_report(console_index)?
        .and_then(|load_report| load_report.cartridge_metadata())
        .is_some_and(|cartridge_metadata| cartridge_metadata.provisioned_e_reader());
    if has_provisioned_e_reader {
        return Ok(());
    }

    Err(DolrusError::new(format!(
        "app-headless expected GBA console {console_index} to already have a cartridge with provisioned e-reader hardware before session step {session_step_index} when --e-reader-scan-card-file-step was configured without a same-step cartridge ROM replacement"
    )))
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
    use super::validate_configured_media_timeline;
    use crate::headless_gba_linked_session_cartridge_save_writeback_files::HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles;
    use crate::headless_gba_linked_session_cartridge_save_writeback_script::{
        HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
    };
    use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
    use crate::headless_gba_linked_session_program_update_script::{
        HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep, HeadlessGbaLinkedSessionProgramUpdateScript,
    };
    use crate::headless_gba_test_media::{build_e_reader_test_cartridge_rom, build_test_cartridge_rom};

    #[test]
    fn validate_media_timeline_rejects_initial_scan_cards_for_cartridges_without_provisioned_e_reader_hardware() {
        std::thread::Builder::new()
            .name("app-headless-media-validation-initial-scan-card-capability-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let validation_error = validate_configured_media_timeline(
                    1,
                    &[Some(
                        HeadlessOwnedGbaProgramLoadRequest::new()
                            .with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000))
                            .with_queued_e_reader_scan_card_bytes(vec![vec![0x12, 0x34]]),
                    )],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                )
                .unwrap_err();

                assert_eq!(
                    validation_error.message(),
                    "app-headless expected GBA console 0 to load a cartridge with provisioned e-reader hardware when --e-reader-scan-card-file was configured"
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn validate_media_timeline_rejects_existing_cartridge_scan_card_steps_for_non_e_reader_cartridges() {
        std::thread::Builder::new()
            .name("app-headless-media-validation-step-scan-card-capability-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let validation_error = validate_configured_media_timeline(
                    1,
                    &[Some(
                        HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_test_cartridge_rom(0x0002_0000)),
                    )],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default()
                        .with_program_update_step(
                            HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, None, vec![vec![0x12, 0x34]]).into(),
                        )
                        .unwrap(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                )
                .unwrap_err();

                assert_eq!(
                    validation_error.message(),
                    "app-headless expected GBA console 0 to already have a cartridge with provisioned e-reader hardware before session step 0 when --e-reader-scan-card-file-step was configured without a same-step cartridge ROM replacement"
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn validate_media_timeline_accepts_scan_card_steps_for_provisioned_e_reader_cartridges() {
        std::thread::Builder::new()
            .name("app-headless-media-validation-step-scan-card-success-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                validate_configured_media_timeline(
                    1,
                    &[Some(
                        HeadlessOwnedGbaProgramLoadRequest::new().with_cartridge_rom_bytes(build_e_reader_test_cartridge_rom(0x0002_0000)),
                    )],
                    &HeadlessGbaLinkedSessionProgramUpdateScript::default()
                        .with_program_update_step(HeadlessGbaLinkedSessionProgramUpdateCartridgeStateStep::new(0, 0, None, vec![vec![0x12, 0x34]]).into())
                        .unwrap(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackFiles::default(),
                    &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
                )
                .unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn validate_media_timeline_rejects_final_exports_for_cartridges_without_save_storage() {
        std::thread::Builder::new()
            .name("app-headless-writeback-validation-no-save-final-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let validation_error = validate_configured_media_timeline(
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
    fn validate_media_timeline_rejects_step_exports_before_same_step_save_updates_enable_signatureless_carts() {
        std::thread::Builder::new()
            .name("app-headless-writeback-validation-no-save-step-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let validation_error = validate_configured_media_timeline(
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
    fn validate_media_timeline_accepts_final_exports_after_save_updates_enable_signatureless_carts() {
        std::thread::Builder::new()
            .name("app-headless-writeback-validation-seeded-final-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                validate_configured_media_timeline(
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
