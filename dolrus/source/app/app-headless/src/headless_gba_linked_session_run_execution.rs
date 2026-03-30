use common_errors::DolrusError;
use emulation_gba_link::GbaGameBoyPlayerJoybusResponse;
use emulation_gba_machine::GbaMachineBootPath;

use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;
use crate::headless_gba_linked_session_applied_joybus_host_transfer_update::{
    HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate,
};
use crate::headless_gba_linked_session_applied_joybus_mode_update::{
    HeadlessGbaLinkedSessionAppliedJoybusModeUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate,
};
use crate::headless_gba_linked_session_applied_joybus_packet_update::{
    HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate,
};
use crate::headless_gba_linked_session_applied_program_update::{
    HeadlessGbaLinkedSessionAppliedProgramClearUpdate, HeadlessGbaLinkedSessionAppliedProgramLoadUpdate, HeadlessGbaLinkedSessionAppliedProgramUpdate,
};
use crate::headless_gba_linked_session_cartridge_save_writeback_capture::HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback;
use crate::headless_gba_linked_session_cartridge_save_writeback_script::{
    HeadlessGbaLinkedSessionCartridgeSaveWritebackScript, HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
};
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_driver_reporting::{
    HeadlessGbaLinkedSessionRunReport, HeadlessGbaLinkedSessionStepReport, HeadlessGbaLinkedSessionWaitedJoybusHostWorkBatch,
};
use crate::headless_gba_linked_session_input_script::{HeadlessGbaLinkedSessionInputScript, HeadlessGbaLinkedSessionPressedKeysStep};
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::{
    HeadlessGbaLinkedSessionJoybusHostTransferScript, HeadlessGbaLinkedSessionJoybusHostTransferStep,
};
use crate::headless_gba_linked_session_joybus_mode_script::{HeadlessGbaLinkedSessionJoybusModeScript, HeadlessGbaLinkedSessionJoybusModeStep};
use crate::headless_gba_linked_session_joybus_packet_script::{HeadlessGbaLinkedSessionJoybusPacketScript, HeadlessGbaLinkedSessionJoybusPacketStep};
use crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionMachineMediaSnapshot;
use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
use crate::headless_gba_linked_session_program_update_script::{
    HeadlessGbaLinkedSessionProgramLoadStep, HeadlessGbaLinkedSessionProgramUpdateScript, HeadlessGbaLinkedSessionProgramUpdateStep,
};
use crate::headless_gba_linked_session_run_outcome::HeadlessGbaLinkedSessionRunOutcome;
use crate::headless_gba_linked_session_runner::{HeadlessGbaLinkedSessionRunConfiguration, HeadlessGbaLinkedSessionRunMode};

pub(crate) fn run_gba_linked_session(configuration: HeadlessGbaLinkedSessionRunConfiguration) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    let linked_session_driver = HeadlessGbaLinkedSessionDriver::new(configuration.session_id(), configuration.machine_count())?;
    run_gba_linked_session_with_driver(configuration, linked_session_driver)
}

pub(crate) fn run_gba_linked_session_with_driver(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    linked_session_driver: HeadlessGbaLinkedSessionDriver,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_with_driver_and_scripts(
        configuration,
        linked_session_driver,
        HeadlessGbaLinkedSessionInputScript::default(),
        HeadlessGbaLinkedSessionJoybusPacketScript::default(),
    )
}

pub(crate) fn run_gba_linked_session_with_driver_and_input_script(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    linked_session_driver: HeadlessGbaLinkedSessionDriver,
    input_script: HeadlessGbaLinkedSessionInputScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_with_driver_and_scripts(
        configuration,
        linked_session_driver,
        input_script,
        HeadlessGbaLinkedSessionJoybusPacketScript::default(),
    )
}

pub(crate) fn run_gba_linked_session_with_driver_and_scripts(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    linked_session_driver: HeadlessGbaLinkedSessionDriver,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
        configuration,
        linked_session_driver,
        HeadlessGbaLinkedSessionProgramUpdateScript::default(),
        HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
        input_script,
        HeadlessGbaLinkedSessionJoybusBootstrap::default(),
        HeadlessGbaLinkedSessionJoybusModeScript::default(),
        HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
        joybus_packet_script,
    )
}

pub(crate) fn run_gba_linked_session_with_owner_configuration(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_with_owner_configuration_and_program_updates(
        configuration,
        HeadlessGbaLinkedSessionProgramUpdateScript::default(),
        HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
        input_script,
        joybus_bootstrap,
        joybus_mode_script,
        joybus_host_transfer_script,
        joybus_packet_script,
    )
}

pub(crate) fn run_gba_linked_session_with_owner_configuration_and_program_updates(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    program_update_script: HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    let linked_session_driver = HeadlessGbaLinkedSessionDriver::new(configuration.session_id(), configuration.machine_count())?;
    run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
        configuration,
        linked_session_driver,
        program_update_script,
        cartridge_save_writeback_script,
        input_script,
        joybus_bootstrap,
        joybus_mode_script,
        joybus_host_transfer_script,
        joybus_packet_script,
    )
}

pub(crate) fn run_gba_linked_session_program_load_requests(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    owned_program_load_requests: Vec<Option<HeadlessOwnedGbaProgramLoadRequest>>,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_program_load_requests_with_owner_configuration_and_program_updates(
        configuration,
        owned_program_load_requests,
        HeadlessGbaLinkedSessionProgramUpdateScript::default(),
        HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
        HeadlessGbaLinkedSessionInputScript::default(),
        HeadlessGbaLinkedSessionJoybusBootstrap::default(),
        HeadlessGbaLinkedSessionJoybusModeScript::default(),
        HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
        HeadlessGbaLinkedSessionJoybusPacketScript::default(),
    )
}

pub(crate) fn run_gba_linked_session_program_load_requests_with_owner_configuration(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    owned_program_load_requests: Vec<Option<HeadlessOwnedGbaProgramLoadRequest>>,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_program_load_requests_with_owner_configuration_and_program_updates(
        configuration,
        owned_program_load_requests,
        HeadlessGbaLinkedSessionProgramUpdateScript::default(),
        HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
        input_script,
        joybus_bootstrap,
        joybus_mode_script,
        joybus_host_transfer_script,
        joybus_packet_script,
    )
}

pub(crate) fn run_gba_linked_session_program_load_requests_with_owner_configuration_and_program_updates(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    owned_program_load_requests: Vec<Option<HeadlessOwnedGbaProgramLoadRequest>>,
    program_update_script: HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    validate_joybus_bootstrap_machine_count(configuration, &joybus_bootstrap)?;
    let mut owned_program_load_requests = owned_program_load_requests;
    joybus_bootstrap.apply_synthesized_program_load_requests(&mut owned_program_load_requests)?;

    let linked_session_driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
        configuration.session_id(),
        configuration.machine_count(),
        &owned_program_load_requests,
    )?;

    run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
        configuration,
        linked_session_driver,
        program_update_script,
        cartridge_save_writeback_script,
        input_script,
        joybus_bootstrap,
        joybus_mode_script,
        joybus_host_transfer_script,
        joybus_packet_script,
    )
}

pub(crate) fn run_gba_linked_session_with_driver_and_owner_configuration(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    linked_session_driver: HeadlessGbaLinkedSessionDriver,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
        configuration,
        linked_session_driver,
        HeadlessGbaLinkedSessionProgramUpdateScript::default(),
        HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
        input_script,
        joybus_bootstrap,
        joybus_mode_script,
        joybus_host_transfer_script,
        joybus_packet_script,
    )
}

pub(crate) fn run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    mut linked_session_driver: HeadlessGbaLinkedSessionDriver,
    program_update_script: HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    validate_driver_matches_run_configuration(configuration, &linked_session_driver)?;
    validate_owner_configuration_targets(
        configuration,
        &program_update_script,
        &cartridge_save_writeback_script,
        &input_script,
        &joybus_bootstrap,
        &joybus_mode_script,
        &joybus_host_transfer_script,
        &joybus_packet_script,
    )?;
    validate_joybus_bootstrap_driver_media(&linked_session_driver, &joybus_bootstrap)?;
    apply_joybus_bootstrap_before_run(&mut linked_session_driver, &joybus_bootstrap)?;

    let mut run_report = HeadlessGbaLinkedSessionRunReport::default();
    let mut applied_program_updates = Vec::new();
    let mut applied_input_updates = Vec::new();
    let mut applied_joybus_mode_updates = Vec::new();
    let mut applied_joybus_host_transfer_updates = Vec::new();
    let mut applied_joybus_packet_updates = Vec::new();
    let mut captured_cartridge_save_writebacks = Vec::new();
    let mut next_program_update_step_index = 0;
    let mut next_cartridge_save_writeback_step_index = 0;
    let mut next_input_step_index = 0;
    let mut next_joybus_mode_step_index = 0;
    let mut next_joybus_host_transfer_step_index = 0;
    let mut next_joybus_packet_step_index = 0;
    let initial_machine_media_snapshots = collect_machine_media_snapshots(&linked_session_driver)?;
    run_report.record_completed_frame_publication_batch(None, linked_session_driver.drain_completed_frame_publications());

    match configuration.run_mode() {
        HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount {
            target_completed_frame_publication_count,
        } => run_until_completed_frame_publication_count_with_scripts(
            &mut linked_session_driver,
            &program_update_script,
            &cartridge_save_writeback_script,
            &input_script,
            &joybus_packet_script,
            &mut next_program_update_step_index,
            &mut next_cartridge_save_writeback_step_index,
            &mut next_input_step_index,
            &mut next_joybus_mode_step_index,
            &mut next_joybus_host_transfer_step_index,
            &mut next_joybus_packet_step_index,
            &mut run_report,
            &mut applied_program_updates,
            &mut captured_cartridge_save_writebacks,
            &mut applied_input_updates,
            &mut applied_joybus_mode_updates,
            &mut applied_joybus_host_transfer_updates,
            &mut applied_joybus_packet_updates,
            configuration.elapsed_cycles_per_step(),
            target_completed_frame_publication_count,
            &joybus_mode_script,
            &joybus_host_transfer_script,
        )?,
        HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { target_session_step_count } => run_for_session_step_count_with_scripts(
            &mut linked_session_driver,
            &program_update_script,
            &cartridge_save_writeback_script,
            &input_script,
            &joybus_packet_script,
            &mut next_program_update_step_index,
            &mut next_cartridge_save_writeback_step_index,
            &mut next_input_step_index,
            &mut next_joybus_mode_step_index,
            &mut next_joybus_host_transfer_step_index,
            &mut next_joybus_packet_step_index,
            &mut run_report,
            &mut applied_program_updates,
            &mut captured_cartridge_save_writebacks,
            &mut applied_input_updates,
            &mut applied_joybus_mode_updates,
            &mut applied_joybus_host_transfer_updates,
            &mut applied_joybus_packet_updates,
            configuration.elapsed_cycles_per_step(),
            target_session_step_count,
            &joybus_mode_script,
            &joybus_host_transfer_script,
        )?,
        HeadlessGbaLinkedSessionRunMode::UntilPendingJoybusHostWork => run_until_pending_joybus_host_work_with_scripts(
            &mut linked_session_driver,
            &program_update_script,
            &cartridge_save_writeback_script,
            &input_script,
            &joybus_packet_script,
            &mut next_program_update_step_index,
            &mut next_cartridge_save_writeback_step_index,
            &mut next_input_step_index,
            &mut next_joybus_mode_step_index,
            &mut next_joybus_host_transfer_step_index,
            &mut next_joybus_packet_step_index,
            &mut run_report,
            &mut applied_program_updates,
            &mut captured_cartridge_save_writebacks,
            &mut applied_input_updates,
            &mut applied_joybus_mode_updates,
            &mut applied_joybus_host_transfer_updates,
            &mut applied_joybus_packet_updates,
            &joybus_mode_script,
            &joybus_host_transfer_script,
        )?,
    }

    let topology_summary = linked_session_driver.linked_session().topology_summary();
    let final_machine_media_snapshots = collect_machine_media_snapshots(&linked_session_driver)?;
    let machine_cartridge_save_bytes = collect_machine_cartridge_save_bytes(&linked_session_driver)?;

    Ok(HeadlessGbaLinkedSessionRunOutcome::new(
        topology_summary.session_id(),
        topology_summary.console_handles().len(),
        initial_machine_media_snapshots,
        final_machine_media_snapshots,
        machine_cartridge_save_bytes,
        applied_program_updates,
        captured_cartridge_save_writebacks,
        applied_input_updates,
        applied_joybus_mode_updates,
        applied_joybus_host_transfer_updates,
        applied_joybus_packet_updates,
        run_report,
    ))
}

fn apply_joybus_bootstrap_before_run(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_bootstrap: &HeadlessGbaLinkedSessionJoybusBootstrap,
) -> Result<(), DolrusError> {
    for bootstrap_target in joybus_bootstrap.bootstrap_targets() {
        linked_session_driver
            .step_machine_until_executed_arm7tdmi_instruction_count(bootstrap_target.console_index(), bootstrap_target.instruction_step_count() as u32)?;
    }

    Ok(())
}

fn validate_joybus_bootstrap_driver_media(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    joybus_bootstrap: &HeadlessGbaLinkedSessionJoybusBootstrap,
) -> Result<(), DolrusError> {
    for bootstrap_target in joybus_bootstrap.bootstrap_targets() {
        let console_index = bootstrap_target.console_index();
        let Some(machine_load_report) = linked_session_driver.machine_load_report(console_index)? else {
            return Err(DolrusError::new(format!(
                "app-headless cannot apply --game-boy-player-joybus-bootstrap-console for GBA console {console_index} to a direct driver run because that console has no preloaded program media; direct driver bootstrap requires multiboot-backed media"
            )));
        };

        if machine_load_report.boot_path() != GbaMachineBootPath::Multiboot {
            return Err(DolrusError::new(format!(
                "app-headless cannot apply --game-boy-player-joybus-bootstrap-console for GBA console {console_index} to a direct driver run because that console booted via {:?} instead of Multiboot",
                machine_load_report.boot_path()
            )));
        }
    }

    Ok(())
}

fn run_until_completed_frame_publication_count_with_scripts(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_update_script: &HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_script: &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: &HeadlessGbaLinkedSessionInputScript,
    joybus_packet_script: &HeadlessGbaLinkedSessionJoybusPacketScript,
    next_program_update_step_index: &mut usize,
    next_cartridge_save_writeback_step_index: &mut usize,
    next_input_step_index: &mut usize,
    next_joybus_mode_step_index: &mut usize,
    next_joybus_host_transfer_step_index: &mut usize,
    next_joybus_packet_step_index: &mut usize,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    applied_program_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedProgramUpdate>,
    captured_cartridge_save_writebacks: &mut Vec<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback>,
    applied_input_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedInputUpdate>,
    applied_joybus_mode_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate>,
    applied_joybus_host_transfer_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate>,
    applied_joybus_packet_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate>,
    elapsed_cycles_per_step: u32,
    target_completed_frame_publication_count: usize,
    joybus_mode_script: &HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: &HeadlessGbaLinkedSessionJoybusHostTransferScript,
) -> Result<(), DolrusError> {
    if run_report.completed_frame_publication_count() >= target_completed_frame_publication_count {
        return Ok(());
    }

    if elapsed_cycles_per_step == 0 {
        return Err(DolrusError::new(format!(
            "app-headless cannot reach {target_completed_frame_publication_count} completed frame publications with a zero-cycle step size"
        )));
    }

    while run_report.completed_frame_publication_count() < target_completed_frame_publication_count {
        apply_owner_updates_for_session_step(
            linked_session_driver,
            program_update_script,
            cartridge_save_writeback_script,
            input_script,
            joybus_packet_script,
            next_program_update_step_index,
            next_cartridge_save_writeback_step_index,
            next_input_step_index,
            next_joybus_mode_step_index,
            next_joybus_host_transfer_step_index,
            next_joybus_packet_step_index,
            run_report.session_step_count(),
            applied_program_updates,
            captured_cartridge_save_writebacks,
            applied_input_updates,
            applied_joybus_mode_updates,
            applied_joybus_host_transfer_updates,
            applied_joybus_packet_updates,
            joybus_mode_script,
            joybus_host_transfer_script,
        )?;
        execute_next_session_step(linked_session_driver, run_report, elapsed_cycles_per_step)?;
    }

    Ok(())
}

fn run_for_session_step_count_with_scripts(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_update_script: &HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_script: &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: &HeadlessGbaLinkedSessionInputScript,
    joybus_packet_script: &HeadlessGbaLinkedSessionJoybusPacketScript,
    next_program_update_step_index: &mut usize,
    next_cartridge_save_writeback_step_index: &mut usize,
    next_input_step_index: &mut usize,
    next_joybus_mode_step_index: &mut usize,
    next_joybus_host_transfer_step_index: &mut usize,
    next_joybus_packet_step_index: &mut usize,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    applied_program_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedProgramUpdate>,
    captured_cartridge_save_writebacks: &mut Vec<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback>,
    applied_input_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedInputUpdate>,
    applied_joybus_mode_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate>,
    applied_joybus_host_transfer_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate>,
    applied_joybus_packet_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate>,
    elapsed_cycles_per_step: u32,
    target_session_step_count: usize,
    joybus_mode_script: &HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: &HeadlessGbaLinkedSessionJoybusHostTransferScript,
) -> Result<(), DolrusError> {
    while run_report.session_step_count() < target_session_step_count {
        apply_owner_updates_for_session_step(
            linked_session_driver,
            program_update_script,
            cartridge_save_writeback_script,
            input_script,
            joybus_packet_script,
            next_program_update_step_index,
            next_cartridge_save_writeback_step_index,
            next_input_step_index,
            next_joybus_mode_step_index,
            next_joybus_host_transfer_step_index,
            next_joybus_packet_step_index,
            run_report.session_step_count(),
            applied_program_updates,
            captured_cartridge_save_writebacks,
            applied_input_updates,
            applied_joybus_mode_updates,
            applied_joybus_host_transfer_updates,
            applied_joybus_packet_updates,
            joybus_mode_script,
            joybus_host_transfer_script,
        )?;
        execute_next_session_step(linked_session_driver, run_report, elapsed_cycles_per_step)?;
    }

    Ok(())
}

fn run_until_pending_joybus_host_work_with_scripts(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_update_script: &HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_script: &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: &HeadlessGbaLinkedSessionInputScript,
    joybus_packet_script: &HeadlessGbaLinkedSessionJoybusPacketScript,
    next_program_update_step_index: &mut usize,
    next_cartridge_save_writeback_step_index: &mut usize,
    next_input_step_index: &mut usize,
    next_joybus_mode_step_index: &mut usize,
    next_joybus_host_transfer_step_index: &mut usize,
    next_joybus_packet_step_index: &mut usize,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    applied_program_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedProgramUpdate>,
    captured_cartridge_save_writebacks: &mut Vec<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback>,
    applied_input_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedInputUpdate>,
    applied_joybus_mode_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate>,
    applied_joybus_host_transfer_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate>,
    applied_joybus_packet_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate>,
    joybus_mode_script: &HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: &HeadlessGbaLinkedSessionJoybusHostTransferScript,
) -> Result<(), DolrusError> {
    let session_step_index = run_report.session_step_count();
    apply_owner_updates_for_session_step(
        linked_session_driver,
        program_update_script,
        cartridge_save_writeback_script,
        input_script,
        joybus_packet_script,
        next_program_update_step_index,
        next_cartridge_save_writeback_step_index,
        next_input_step_index,
        next_joybus_mode_step_index,
        next_joybus_host_transfer_step_index,
        next_joybus_packet_step_index,
        session_step_index,
        applied_program_updates,
        captured_cartridge_save_writebacks,
        applied_input_updates,
        applied_joybus_mode_updates,
        applied_joybus_host_transfer_updates,
        applied_joybus_packet_updates,
        joybus_mode_script,
        joybus_host_transfer_script,
    )?;
    run_report.record_waited_joybus_host_work(
        session_step_index,
        linked_session_driver.wait_for_and_service_pending_joybus_host_command_batch()?,
    );
    run_report.record_completed_frame_publication_batch(Some(session_step_index), linked_session_driver.drain_completed_frame_publications());
    run_report.record_session_step();

    Ok(())
}

fn apply_owner_updates_for_session_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_update_script: &HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_script: &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: &HeadlessGbaLinkedSessionInputScript,
    joybus_packet_script: &HeadlessGbaLinkedSessionJoybusPacketScript,
    next_program_update_step_index: &mut usize,
    next_cartridge_save_writeback_step_index: &mut usize,
    next_input_step_index: &mut usize,
    next_joybus_mode_step_index: &mut usize,
    next_joybus_host_transfer_step_index: &mut usize,
    next_joybus_packet_step_index: &mut usize,
    session_step_index: usize,
    applied_program_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedProgramUpdate>,
    captured_cartridge_save_writebacks: &mut Vec<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback>,
    applied_input_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedInputUpdate>,
    applied_joybus_mode_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate>,
    applied_joybus_host_transfer_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate>,
    applied_joybus_packet_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate>,
    joybus_mode_script: &HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: &HeadlessGbaLinkedSessionJoybusHostTransferScript,
) -> Result<(), DolrusError> {
    captured_cartridge_save_writebacks.extend(capture_cartridge_save_writebacks_for_session_step(
        linked_session_driver,
        cartridge_save_writeback_script,
        next_cartridge_save_writeback_step_index,
        session_step_index,
    )?);
    applied_program_updates.extend(apply_program_updates_for_session_step(
        linked_session_driver,
        program_update_script,
        next_program_update_step_index,
        session_step_index,
    )?);
    applied_input_updates.extend(apply_input_updates_for_session_step(
        linked_session_driver,
        input_script,
        next_input_step_index,
        session_step_index,
    )?);
    applied_joybus_mode_updates.extend(apply_joybus_mode_updates_for_session_step(
        linked_session_driver,
        joybus_mode_script,
        next_joybus_mode_step_index,
        session_step_index,
    )?);
    applied_joybus_host_transfer_updates.extend(apply_joybus_host_transfer_updates_for_session_step(
        linked_session_driver,
        joybus_host_transfer_script,
        next_joybus_host_transfer_step_index,
        session_step_index,
    )?);
    applied_joybus_packet_updates.extend(apply_joybus_packet_updates_for_session_step(
        linked_session_driver,
        joybus_packet_script,
        next_joybus_packet_step_index,
        session_step_index,
    )?);

    Ok(())
}

fn capture_cartridge_save_writebacks_for_session_step(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    cartridge_save_writeback_script: &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    next_cartridge_save_writeback_step_index: &mut usize,
    session_step_index: usize,
) -> Result<Vec<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback>, DolrusError> {
    let mut captured_writebacks = Vec::new();

    while let Some(writeback_step) = cartridge_save_writeback_script
        .writeback_steps()
        .get(*next_cartridge_save_writeback_step_index)
    {
        if writeback_step.session_step_index() != session_step_index {
            break;
        }

        captured_writebacks.push(capture_cartridge_save_writeback_for_step(linked_session_driver, writeback_step)?);
        *next_cartridge_save_writeback_step_index += 1;
    }

    Ok(captured_writebacks)
}

fn capture_cartridge_save_writeback_for_step(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    writeback_step: &HeadlessGbaLinkedSessionCartridgeSaveWritebackStep,
) -> Result<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback, DolrusError> {
    let console_index = writeback_step.console_index();
    let session_step_index = writeback_step.session_step_index();
    let cartridge_save_bytes = linked_session_driver.cartridge_save_bytes(console_index)?.ok_or_else(|| {
        DolrusError::new(format!(
            "app-headless expected cartridge save bytes for GBA console {console_index} at session step {session_step_index} when --cartridge-save-output-file-step was configured"
        ))
    })?;
    let machine_media_provenance = linked_session_driver.machine_media_provenance(console_index)?.ok_or_else(|| {
        DolrusError::new(format!(
            "app-headless expected current media provenance for GBA console {console_index} at session step {session_step_index} when --cartridge-save-output-file-step was configured"
        ))
    })?;
    let cartridge_rom_source_path = linked_session_driver
        .machine_cartridge_rom_source_path(console_index)?
        .map(ToOwned::to_owned);

    Ok(HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback::new(
        console_index,
        session_step_index,
        machine_media_provenance,
        cartridge_rom_source_path,
        writeback_step.output_file_path().to_owned(),
        cartridge_save_bytes,
    ))
}

fn apply_program_updates_for_session_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_update_script: &HeadlessGbaLinkedSessionProgramUpdateScript,
    next_program_update_step_index: &mut usize,
    session_step_index: usize,
) -> Result<Vec<HeadlessGbaLinkedSessionAppliedProgramUpdate>, DolrusError> {
    let mut applied_program_updates = Vec::new();

    while let Some(program_update_step) = program_update_script
        .program_update_steps()
        .get(*next_program_update_step_index)
    {
        if program_update_step.session_step_index() != session_step_index {
            break;
        }

        applied_program_updates.push(apply_program_update_step(linked_session_driver, program_update_step)?);
        *next_program_update_step_index += 1;
    }

    Ok(applied_program_updates)
}

fn apply_program_update_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_update_step: &HeadlessGbaLinkedSessionProgramUpdateStep,
) -> Result<HeadlessGbaLinkedSessionAppliedProgramUpdate, DolrusError> {
    match program_update_step {
        HeadlessGbaLinkedSessionProgramUpdateStep::Load(program_load_step) => apply_program_load_step(linked_session_driver, program_load_step),
        HeadlessGbaLinkedSessionProgramUpdateStep::Clear(program_clear_step) => {
            linked_session_driver.clear_machine_program(program_clear_step.console_index())?;
            Ok(HeadlessGbaLinkedSessionAppliedProgramClearUpdate::new(program_clear_step.session_step_index(), program_clear_step.console_index()).into())
        }
    }
}

fn apply_program_load_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    program_load_step: &HeadlessGbaLinkedSessionProgramLoadStep,
) -> Result<HeadlessGbaLinkedSessionAppliedProgramUpdate, DolrusError> {
    let load_report = linked_session_driver.load_machine_program_with_provenance(
        program_load_step.console_index(),
        program_load_step.load_request().as_program_load_request(),
        program_load_step.load_request().provenance(),
        program_load_step.load_request().cartridge_rom_source_path(),
    )?;

    Ok(HeadlessGbaLinkedSessionAppliedProgramLoadUpdate::new(
        program_load_step.session_step_index(),
        program_load_step.console_index(),
        load_report,
        program_load_step.load_request().provenance(),
        program_load_step
            .load_request()
            .cartridge_rom_source_path()
            .map(ToOwned::to_owned),
    )
    .into())
}

fn apply_joybus_mode_updates_for_session_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_mode_script: &HeadlessGbaLinkedSessionJoybusModeScript,
    next_joybus_mode_step_index: &mut usize,
    session_step_index: usize,
) -> Result<Vec<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate>, DolrusError> {
    let mut applied_joybus_mode_updates = Vec::new();

    while let Some(joybus_mode_step) = joybus_mode_script
        .joybus_mode_steps()
        .get(*next_joybus_mode_step_index)
    {
        if joybus_mode_step.session_step_index() != session_step_index {
            break;
        }

        applied_joybus_mode_updates.push(apply_joybus_mode_step(linked_session_driver, *joybus_mode_step)?);
        *next_joybus_mode_step_index += 1;
    }

    Ok(applied_joybus_mode_updates)
}

fn apply_joybus_mode_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_mode_step: HeadlessGbaLinkedSessionJoybusModeStep,
) -> Result<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate, DolrusError> {
    let session_step_index = joybus_mode_step.session_step_index();
    let console_index = joybus_mode_step.console_index();
    let joybus_control = joybus_mode_step.joybus_control();
    let joybus_status = joybus_mode_step.joybus_status();

    match joybus_mode_step {
        HeadlessGbaLinkedSessionJoybusModeStep::GameBoyPlayer(_) => {
            linked_session_driver.prime_game_boy_player_joybus_mode(console_index, joybus_control, joybus_status)?;

            Ok(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate::new(session_step_index, console_index, joybus_control, joybus_status).into())
        }
    }
}

fn apply_joybus_host_transfer_updates_for_session_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_host_transfer_script: &HeadlessGbaLinkedSessionJoybusHostTransferScript,
    next_joybus_host_transfer_step_index: &mut usize,
    session_step_index: usize,
) -> Result<Vec<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate>, DolrusError> {
    let mut applied_joybus_host_transfer_updates = Vec::new();

    while let Some(joybus_host_transfer_step) = joybus_host_transfer_script
        .joybus_host_transfer_steps()
        .get(*next_joybus_host_transfer_step_index)
    {
        if joybus_host_transfer_step.session_step_index() != session_step_index {
            break;
        }

        applied_joybus_host_transfer_updates.push(apply_joybus_host_transfer_step(linked_session_driver, *joybus_host_transfer_step)?);
        *next_joybus_host_transfer_step_index += 1;
    }

    Ok(applied_joybus_host_transfer_updates)
}

fn apply_joybus_host_transfer_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_host_transfer_step: HeadlessGbaLinkedSessionJoybusHostTransferStep,
) -> Result<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate, DolrusError> {
    let session_step_index = joybus_host_transfer_step.session_step_index();
    let console_index = joybus_host_transfer_step.console_index();
    let joybus_control = joybus_host_transfer_step.joybus_control();
    let joybus_status = joybus_host_transfer_step.joybus_status();
    let joybus_transmit_data = joybus_host_transfer_step.joybus_transmit_data();

    match joybus_host_transfer_step {
        HeadlessGbaLinkedSessionJoybusHostTransferStep::GameBoyPlayer(_) => {
            linked_session_driver.prime_game_boy_player_joybus_host_transfer_request(console_index, joybus_control, joybus_status, joybus_transmit_data)?;

            Ok(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate::new(
                session_step_index,
                console_index,
                joybus_control,
                joybus_status,
                joybus_transmit_data,
            )
            .into())
        }
    }
}

fn execute_next_session_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    elapsed_cycles_per_step: u32,
) -> Result<(), DolrusError> {
    let step_report = linked_session_driver.step(elapsed_cycles_per_step)?;
    if step_report.blocked_on_joybus_host_work() {
        run_report.record_waited_joybus_host_work(
            run_report.session_step_count(),
            service_blocked_step_joybus_host_work(linked_session_driver, &step_report)?,
        );
        return Ok(());
    }

    run_report.record_session_step();
    run_report.record_completed_frame_publication_batch(
        Some(run_report.session_step_count() - 1),
        linked_session_driver.drain_completed_frame_publications(),
    );

    Ok(())
}

fn service_blocked_step_joybus_host_work(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    step_report: &HeadlessGbaLinkedSessionStepReport,
) -> Result<HeadlessGbaLinkedSessionWaitedJoybusHostWorkBatch, DolrusError> {
    let pending_joybus_host_command_requests = step_report.pending_joybus_host_command_requests().to_vec();
    let serviced_joybus_commands = linked_session_driver.service_pending_joybus_host_command_batch(step_report.pending_joybus_host_command_request_count())?;

    Ok(HeadlessGbaLinkedSessionWaitedJoybusHostWorkBatch::new(
        pending_joybus_host_command_requests,
        serviced_joybus_commands,
    ))
}

fn apply_input_updates_for_session_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    input_script: &HeadlessGbaLinkedSessionInputScript,
    next_input_step_index: &mut usize,
    session_step_index: usize,
) -> Result<Vec<HeadlessGbaLinkedSessionAppliedInputUpdate>, DolrusError> {
    let mut applied_input_updates = Vec::new();

    while let Some(pressed_keys_step) = input_script.pressed_keys_steps().get(*next_input_step_index) {
        if pressed_keys_step.session_step_index() != session_step_index {
            break;
        }

        applied_input_updates.push(apply_pressed_keys_step(linked_session_driver, *pressed_keys_step)?);
        *next_input_step_index += 1;
    }

    Ok(applied_input_updates)
}

fn apply_pressed_keys_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    pressed_keys_step: HeadlessGbaLinkedSessionPressedKeysStep,
) -> Result<HeadlessGbaLinkedSessionAppliedInputUpdate, DolrusError> {
    let keypad_irq_requested = linked_session_driver.set_pressed_keys(pressed_keys_step.console_index(), pressed_keys_step.pressed_keys_mask())?;

    Ok(HeadlessGbaLinkedSessionAppliedInputUpdate::new(
        pressed_keys_step.session_step_index(),
        pressed_keys_step.console_index(),
        pressed_keys_step.pressed_keys_mask(),
        keypad_irq_requested,
    ))
}

fn apply_joybus_packet_updates_for_session_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_packet_script: &HeadlessGbaLinkedSessionJoybusPacketScript,
    next_joybus_packet_step_index: &mut usize,
    session_step_index: usize,
) -> Result<Vec<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate>, DolrusError> {
    let mut applied_joybus_packet_updates = Vec::new();

    while let Some(joybus_packet_step) = joybus_packet_script
        .joybus_packet_steps()
        .get(*next_joybus_packet_step_index)
    {
        if joybus_packet_step.session_step_index() != session_step_index {
            break;
        }

        applied_joybus_packet_updates.push(apply_joybus_packet_step(linked_session_driver, *joybus_packet_step)?);
        *next_joybus_packet_step_index += 1;
    }

    Ok(applied_joybus_packet_updates)
}

fn apply_joybus_packet_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_packet_step: HeadlessGbaLinkedSessionJoybusPacketStep,
) -> Result<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, DolrusError> {
    match joybus_packet_step {
        HeadlessGbaLinkedSessionJoybusPacketStep::GameBoyPlayer(joybus_packet_step) => {
            let (command_packet, command_len) = joybus_packet_step.command().encode();
            let (response_packet, response_len) =
                linked_session_driver.execute_joybus_command_packet(joybus_packet_step.console_index(), &command_packet[..command_len])?;
            let response = GbaGameBoyPlayerJoybusResponse::decode(joybus_packet_step.command(), &response_packet[..response_len])?;

            Ok(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate::new(
                joybus_packet_step.session_step_index(),
                joybus_packet_step.console_index(),
                joybus_packet_step.command(),
                response,
            )
            .into())
        }
    }
}

fn validate_driver_matches_run_configuration(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
) -> Result<(), DolrusError> {
    let topology_summary = linked_session_driver.linked_session().topology_summary();
    let attached_console_count = topology_summary.console_handles().len();

    if topology_summary.session_id() != configuration.session_id() {
        return Err(DolrusError::new(format!(
            "app-headless expected linked-session driver session id {} from the run configuration, but the provided driver uses session id {}",
            configuration.session_id().0,
            topology_summary.session_id().0
        )));
    }

    if attached_console_count != configuration.machine_count() {
        return Err(DolrusError::new(format!(
            "app-headless expected {} attached GBA consoles from the run configuration, but the provided driver contains {attached_console_count}",
            configuration.machine_count()
        )));
    }

    Ok(())
}

fn validate_owner_configuration_targets(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    program_update_script: &HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_script: &HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: &HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: &HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: &HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: &HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: &HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<(), DolrusError> {
    let highest_configured_console_index = [
        program_update_script.highest_configured_console_index(),
        cartridge_save_writeback_script.highest_configured_console_index(),
        input_script.highest_configured_console_index(),
        joybus_bootstrap.highest_configured_console_index(),
        joybus_mode_script.highest_configured_console_index(),
        joybus_host_transfer_script.highest_configured_console_index(),
        joybus_packet_script.highest_configured_console_index(),
    ]
    .into_iter()
    .flatten()
    .max();

    let Some(highest_configured_console_index) = highest_configured_console_index else {
        return Ok(());
    };

    let attached_console_count = configuration.machine_count();
    if highest_configured_console_index < attached_console_count {
        return Ok(());
    }

    Err(DolrusError::new(format!(
        "app-headless expected owner configuration to stay within {attached_console_count} attached GBA consoles, but it targeted GBA console {highest_configured_console_index}"
    )))
}

fn validate_joybus_bootstrap_machine_count(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    joybus_bootstrap: &HeadlessGbaLinkedSessionJoybusBootstrap,
) -> Result<(), DolrusError> {
    let Some(highest_bootstrap_console_index) = joybus_bootstrap.highest_configured_console_index() else {
        return Ok(());
    };

    if highest_bootstrap_console_index < configuration.machine_count() {
        return Ok(());
    }

    Err(DolrusError::new(format!(
        "app-headless expected owner configuration to stay within {} attached GBA consoles, but it targeted GBA console {}",
        configuration.machine_count(),
        highest_bootstrap_console_index
    )))
}

fn collect_machine_media_snapshots(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver
) -> Result<Vec<HeadlessGbaLinkedSessionMachineMediaSnapshot>, DolrusError> {
    (0..linked_session_driver
        .linked_session()
        .topology_summary()
        .console_handles()
        .len())
        .map(|console_index| {
            Ok(HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
                linked_session_driver
                    .machine_load_report(console_index)?
                    .cloned(),
                linked_session_driver.machine_media_provenance(console_index)?,
                linked_session_driver
                    .machine_cartridge_rom_source_path(console_index)?
                    .map(ToOwned::to_owned),
            ))
        })
        .collect()
}

fn collect_machine_cartridge_save_bytes(linked_session_driver: &HeadlessGbaLinkedSessionDriver) -> Result<Vec<Option<Vec<u8>>>, DolrusError> {
    (0..linked_session_driver
        .linked_session()
        .topology_summary()
        .console_handles()
        .len())
        .map(|console_index| linked_session_driver.cartridge_save_bytes(console_index))
        .collect()
}
