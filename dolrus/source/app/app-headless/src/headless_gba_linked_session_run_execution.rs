use common_errors::DolrusError;
use emulation_gba_machine::GbaMachineBootPath;

use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;
use crate::headless_gba_linked_session_applied_joybus_host_transfer_update::HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate;
use crate::headless_gba_linked_session_applied_joybus_mode_update::HeadlessGbaLinkedSessionAppliedJoybusModeUpdate;
use crate::headless_gba_linked_session_applied_joybus_packet_update::HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate;
use crate::headless_gba_linked_session_applied_program_update::HeadlessGbaLinkedSessionAppliedProgramUpdate;
use crate::headless_gba_linked_session_cartridge_save_writeback_capture::HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback;
use crate::headless_gba_linked_session_cartridge_save_writeback_script::HeadlessGbaLinkedSessionCartridgeSaveWritebackScript;
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_driver_reporting::HeadlessGbaLinkedSessionRunReport;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
use crate::headless_gba_linked_session_machine_media_snapshot::{
    HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot, HeadlessGbaLinkedSessionMachineMediaSnapshot,
};
use crate::headless_gba_linked_session_owner_step_updates::{
    HeadlessGbaLinkedSessionOwnerStepCursor, HeadlessGbaLinkedSessionOwnerStepScripts, apply_owner_updates_for_session_step,
};
use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
use crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateScript;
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
    let owner_step_scripts = HeadlessGbaLinkedSessionOwnerStepScripts::new(
        &program_update_script,
        &cartridge_save_writeback_script,
        &input_script,
        &joybus_mode_script,
        &joybus_host_transfer_script,
        &joybus_packet_script,
    );
    let mut owner_step_cursor = HeadlessGbaLinkedSessionOwnerStepCursor::default();
    let mut applied_program_updates = Vec::new();
    let mut applied_input_updates = Vec::new();
    let mut applied_joybus_mode_updates = Vec::new();
    let mut applied_joybus_host_transfer_updates = Vec::new();
    let mut applied_joybus_packet_updates = Vec::new();
    let mut captured_cartridge_save_writebacks = Vec::new();
    let initial_machine_media_snapshots = collect_machine_media_snapshots(&linked_session_driver)?;
    run_report.record_completed_frame_publication_batch(None, linked_session_driver.drain_completed_frame_publications());

    match configuration.run_mode() {
        HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount {
            target_completed_frame_publication_count,
        } => run_until_completed_frame_publication_count_with_scripts(
            &mut linked_session_driver,
            &owner_step_scripts,
            &mut owner_step_cursor,
            &mut run_report,
            &mut applied_program_updates,
            &mut captured_cartridge_save_writebacks,
            &mut applied_input_updates,
            &mut applied_joybus_mode_updates,
            &mut applied_joybus_host_transfer_updates,
            &mut applied_joybus_packet_updates,
            configuration.elapsed_cycles_per_step(),
            target_completed_frame_publication_count,
        )?,
        HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { target_session_step_count } => run_for_session_step_count_with_scripts(
            &mut linked_session_driver,
            &owner_step_scripts,
            &mut owner_step_cursor,
            &mut run_report,
            &mut applied_program_updates,
            &mut captured_cartridge_save_writebacks,
            &mut applied_input_updates,
            &mut applied_joybus_mode_updates,
            &mut applied_joybus_host_transfer_updates,
            &mut applied_joybus_packet_updates,
            configuration.elapsed_cycles_per_step(),
            target_session_step_count,
        )?,
        HeadlessGbaLinkedSessionRunMode::UntilPendingJoybusHostWorkBatchCount {
            target_pending_joybus_host_work_batch_count,
        } => run_until_pending_joybus_host_work_batch_count_with_scripts(
            &mut linked_session_driver,
            &owner_step_scripts,
            &mut owner_step_cursor,
            &mut run_report,
            &mut applied_program_updates,
            &mut captured_cartridge_save_writebacks,
            &mut applied_input_updates,
            &mut applied_joybus_mode_updates,
            &mut applied_joybus_host_transfer_updates,
            &mut applied_joybus_packet_updates,
            target_pending_joybus_host_work_batch_count,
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
    owner_step_scripts: &HeadlessGbaLinkedSessionOwnerStepScripts<'_>,
    owner_step_cursor: &mut HeadlessGbaLinkedSessionOwnerStepCursor,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    applied_program_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedProgramUpdate>,
    captured_cartridge_save_writebacks: &mut Vec<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback>,
    applied_input_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedInputUpdate>,
    applied_joybus_mode_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate>,
    applied_joybus_host_transfer_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate>,
    applied_joybus_packet_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate>,
    elapsed_cycles_per_step: u32,
    target_completed_frame_publication_count: usize,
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
            owner_step_scripts,
            owner_step_cursor,
            run_report.session_step_count(),
            applied_program_updates,
            captured_cartridge_save_writebacks,
            applied_input_updates,
            applied_joybus_mode_updates,
            applied_joybus_host_transfer_updates,
            applied_joybus_packet_updates,
        )?;
        execute_next_session_step(linked_session_driver, run_report, elapsed_cycles_per_step)?;
    }

    Ok(())
}

fn run_for_session_step_count_with_scripts(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    owner_step_scripts: &HeadlessGbaLinkedSessionOwnerStepScripts<'_>,
    owner_step_cursor: &mut HeadlessGbaLinkedSessionOwnerStepCursor,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    applied_program_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedProgramUpdate>,
    captured_cartridge_save_writebacks: &mut Vec<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback>,
    applied_input_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedInputUpdate>,
    applied_joybus_mode_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate>,
    applied_joybus_host_transfer_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate>,
    applied_joybus_packet_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate>,
    elapsed_cycles_per_step: u32,
    target_session_step_count: usize,
) -> Result<(), DolrusError> {
    while run_report.session_step_count() < target_session_step_count {
        apply_owner_updates_for_session_step(
            linked_session_driver,
            owner_step_scripts,
            owner_step_cursor,
            run_report.session_step_count(),
            applied_program_updates,
            captured_cartridge_save_writebacks,
            applied_input_updates,
            applied_joybus_mode_updates,
            applied_joybus_host_transfer_updates,
            applied_joybus_packet_updates,
        )?;
        execute_next_session_step(linked_session_driver, run_report, elapsed_cycles_per_step)?;
    }

    Ok(())
}

fn run_until_pending_joybus_host_work_batch_count_with_scripts(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    owner_step_scripts: &HeadlessGbaLinkedSessionOwnerStepScripts<'_>,
    owner_step_cursor: &mut HeadlessGbaLinkedSessionOwnerStepCursor,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    applied_program_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedProgramUpdate>,
    captured_cartridge_save_writebacks: &mut Vec<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback>,
    applied_input_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedInputUpdate>,
    applied_joybus_mode_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate>,
    applied_joybus_host_transfer_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate>,
    applied_joybus_packet_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate>,
    target_pending_joybus_host_work_batch_count: usize,
) -> Result<(), DolrusError> {
    while run_report.blocked_joybus_host_work_reports().len() < target_pending_joybus_host_work_batch_count {
        let session_step_index = run_report.session_step_count();
        apply_owner_updates_for_session_step(
            linked_session_driver,
            owner_step_scripts,
            owner_step_cursor,
            session_step_index,
            applied_program_updates,
            captured_cartridge_save_writebacks,
            applied_input_updates,
            applied_joybus_mode_updates,
            applied_joybus_host_transfer_updates,
            applied_joybus_packet_updates,
        )?;
        run_report.record_blocked_joybus_host_work_batch(
            session_step_index,
            linked_session_driver.wait_for_and_service_pending_joybus_host_command_batch()?,
        );
        run_report.record_completed_frame_publication_batch(Some(session_step_index), linked_session_driver.drain_completed_frame_publications());
        run_report.record_session_step();
    }

    Ok(())
}

fn execute_next_session_step(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    elapsed_cycles_per_step: u32,
) -> Result<(), DolrusError> {
    let (_step_report, blocked_joybus_host_work_batch) = linked_session_driver.step_and_service_blocked_joybus_host_work(elapsed_cycles_per_step)?;
    if let Some(blocked_joybus_host_work_batch) = blocked_joybus_host_work_batch {
        run_report.record_blocked_joybus_host_work_batch(run_report.session_step_count(), blocked_joybus_host_work_batch);
        return Ok(());
    }

    run_report.record_session_step();
    run_report.record_completed_frame_publication_batch(
        Some(run_report.session_step_count() - 1),
        linked_session_driver.drain_completed_frame_publications(),
    );

    Ok(())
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
            )
            .with_cartridge_hardware_snapshot(collect_machine_cartridge_hardware_snapshot(linked_session_driver, console_index)?))
        })
        .collect()
}

fn collect_machine_cartridge_hardware_snapshot(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    console_index: usize,
) -> Result<Option<HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot>, DolrusError> {
    let machine = linked_session_driver.linked_session().machine(console_index)?;

    if machine.cartridge_header()?.is_none() {
        return Ok(None);
    }

    let provisioned_rtc_gpio = machine.cartridge_provisioned_rtc_gpio()?;
    let provisioned_e_reader = machine.cartridge_provisioned_e_reader()?;
    let provisioned_light_sensor = machine.cartridge_provisioned_light_sensor()?;
    let provisioned_gyro_sensor = machine.cartridge_provisioned_gyro_sensor()?;
    let provisioned_rumble = machine.cartridge_provisioned_rumble()?;
    let provisioned_tilt_sensor = machine.cartridge_provisioned_tilt_sensor()?;
    let pending_e_reader_scan_card_count = machine.cartridge_pending_e_reader_scan_card_count()?;
    let e_reader_scan_status = machine.cartridge_e_reader_scan_status()?;
    let e_reader_scan_enabled = e_reader_scan_status.is_some_and(|scan_status| scan_status.scan_enabled());
    let e_reader_scan_x = e_reader_scan_status.map_or(0, |scan_status| scan_status.scan_x());
    let e_reader_scan_y = e_reader_scan_status.map_or(0, |scan_status| scan_status.scan_y());
    let e_reader_configured_scan_height = e_reader_scan_status.map_or(0, |scan_status| scan_status.configured_scan_height());
    let e_reader_current_scanline_block_loaded = e_reader_scan_status.is_some_and(|scan_status| scan_status.current_scanline_block_loaded());
    let e_reader_activated_scan_card_count = e_reader_scan_status.map_or(0, |scan_status| scan_status.activated_scan_card_count());
    let e_reader_queued_scan_card_count = e_reader_scan_status.map_or(0, |scan_status| scan_status.queued_scan_card_count());
    let e_reader_active_scan_card_scanline_block_count = e_reader_scan_status.map_or(0, |scan_status| scan_status.active_scan_card_scanline_block_count());
    let e_reader_remaining_scanline_block_count = e_reader_scan_status.map_or(0, |scan_status| scan_status.remaining_scanline_block_count());
    let rumble_active = machine.cartridge_rumble_active()?;

    if !provisioned_rtc_gpio
        && !provisioned_e_reader
        && !provisioned_light_sensor
        && !provisioned_gyro_sensor
        && !provisioned_rumble
        && !provisioned_tilt_sensor
        && pending_e_reader_scan_card_count == 0
        && !e_reader_scan_enabled
        && e_reader_scan_x == 0
        && e_reader_scan_y == 0
        && e_reader_configured_scan_height == 0
        && !e_reader_current_scanline_block_loaded
        && e_reader_activated_scan_card_count == 0
        && e_reader_queued_scan_card_count == 0
        && e_reader_active_scan_card_scanline_block_count == 0
        && e_reader_remaining_scanline_block_count == 0
        && !rumble_active
    {
        return Ok(None);
    }

    Ok(Some(HeadlessGbaLinkedSessionMachineCartridgeHardwareSnapshot::new(
        provisioned_rtc_gpio,
        provisioned_e_reader,
        provisioned_light_sensor,
        provisioned_gyro_sensor,
        provisioned_rumble,
        provisioned_tilt_sensor,
        pending_e_reader_scan_card_count,
        e_reader_scan_enabled,
        e_reader_scan_x,
        e_reader_scan_y,
        e_reader_configured_scan_height,
        e_reader_current_scanline_block_loaded,
        e_reader_activated_scan_card_count,
        e_reader_queued_scan_card_count,
        e_reader_active_scan_card_scanline_block_count,
        e_reader_remaining_scanline_block_count,
        rumble_active,
    )))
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
