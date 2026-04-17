mod run_preflight;
mod session_step_execution;

use common_errors::DolrusError;

use crate::headless_gba_linked_session_cartridge_save_writeback_script::HeadlessGbaLinkedSessionCartridgeSaveWritebackScript;
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_driver_reporting::HeadlessGbaLinkedSessionRunReport;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
use crate::headless_gba_linked_session_owner_step_results::HeadlessGbaLinkedSessionOwnerStepResults;
use crate::headless_gba_linked_session_owner_step_updates::{HeadlessGbaLinkedSessionOwnerStepCursor, HeadlessGbaLinkedSessionOwnerStepScripts};
use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
use crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateScript;
use crate::headless_gba_linked_session_run_outcome::HeadlessGbaLinkedSessionRunOutcome;
use crate::headless_gba_linked_session_runner::{HeadlessGbaLinkedSessionRunConfiguration, HeadlessGbaLinkedSessionRunMode};
use run_preflight::{
    apply_joybus_bootstrap_before_run, validate_driver_matches_run_configuration, validate_joybus_bootstrap_driver_media,
    validate_joybus_bootstrap_machine_count, validate_owner_configuration_targets,
};
use session_step_execution::{
    collect_machine_cartridge_save_bytes, collect_machine_media_snapshots, run_for_session_step_count_with_scripts,
    run_until_completed_frame_publication_count_with_scripts, run_until_pending_joybus_host_work_batch_count_with_scripts,
    run_until_visible_frame_publication_count_with_scripts,
};

#[cfg(test)]
pub(crate) fn run_gba_linked_session(configuration: HeadlessGbaLinkedSessionRunConfiguration) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_with_execution_diagnostics_enabled(configuration, true)
}

pub(crate) fn run_gba_linked_session_with_execution_diagnostics_enabled(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    execution_diagnostics_enabled: bool,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    let linked_session_driver = HeadlessGbaLinkedSessionDriver::new(configuration.session_id(), configuration.machine_count())?;
    run_gba_linked_session_with_driver_and_execution_diagnostics_enabled(configuration, linked_session_driver, execution_diagnostics_enabled)
}

#[cfg(test)]
pub(crate) fn run_gba_linked_session_with_driver(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    linked_session_driver: HeadlessGbaLinkedSessionDriver,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_with_driver_and_execution_diagnostics_enabled(configuration, linked_session_driver, true)
}

pub(crate) fn run_gba_linked_session_with_driver_and_execution_diagnostics_enabled(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    mut linked_session_driver: HeadlessGbaLinkedSessionDriver,
    execution_diagnostics_enabled: bool,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    linked_session_driver.set_execution_diagnostics_enabled(execution_diagnostics_enabled)?;
    run_gba_linked_session_with_driver_and_scripts(
        configuration,
        linked_session_driver,
        HeadlessGbaLinkedSessionInputScript::default(),
        HeadlessGbaLinkedSessionJoybusPacketScript::default(),
    )
}

#[cfg(test)]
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

#[cfg(test)]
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

#[cfg(test)]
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
    run_gba_linked_session_with_owner_configuration_and_program_updates_and_execution_diagnostics_enabled(
        configuration,
        program_update_script,
        cartridge_save_writeback_script,
        input_script,
        joybus_bootstrap,
        joybus_mode_script,
        joybus_host_transfer_script,
        joybus_packet_script,
        true,
    )
}

pub(crate) fn run_gba_linked_session_with_owner_configuration_and_program_updates_and_execution_diagnostics_enabled(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    program_update_script: HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
    execution_diagnostics_enabled: bool,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    let linked_session_driver = HeadlessGbaLinkedSessionDriver::new(configuration.session_id(), configuration.machine_count())?;
    run_gba_linked_session_with_driver_and_execution_diagnostics_enabled_and_owner_configuration_and_program_updates(
        configuration,
        linked_session_driver,
        program_update_script,
        cartridge_save_writeback_script,
        input_script,
        joybus_bootstrap,
        joybus_mode_script,
        joybus_host_transfer_script,
        joybus_packet_script,
        execution_diagnostics_enabled,
    )
}

#[cfg(test)]
pub(crate) fn run_gba_linked_session_program_load_requests(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    owned_program_load_requests: Vec<Option<HeadlessOwnedGbaProgramLoadRequest>>,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_program_load_requests_with_execution_diagnostics_enabled(configuration, owned_program_load_requests, true)
}

pub(crate) fn run_gba_linked_session_program_load_requests_with_execution_diagnostics_enabled(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    owned_program_load_requests: Vec<Option<HeadlessOwnedGbaProgramLoadRequest>>,
    execution_diagnostics_enabled: bool,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_program_load_requests_with_owner_configuration_and_program_updates_and_execution_diagnostics_enabled(
        configuration,
        owned_program_load_requests,
        HeadlessGbaLinkedSessionProgramUpdateScript::default(),
        HeadlessGbaLinkedSessionCartridgeSaveWritebackScript::default(),
        HeadlessGbaLinkedSessionInputScript::default(),
        HeadlessGbaLinkedSessionJoybusBootstrap::default(),
        HeadlessGbaLinkedSessionJoybusModeScript::default(),
        HeadlessGbaLinkedSessionJoybusHostTransferScript::default(),
        HeadlessGbaLinkedSessionJoybusPacketScript::default(),
        execution_diagnostics_enabled,
    )
}

#[cfg(test)]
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

#[cfg(test)]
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
    run_gba_linked_session_program_load_requests_with_owner_configuration_and_program_updates_and_execution_diagnostics_enabled(
        configuration,
        owned_program_load_requests,
        program_update_script,
        cartridge_save_writeback_script,
        input_script,
        joybus_bootstrap,
        joybus_mode_script,
        joybus_host_transfer_script,
        joybus_packet_script,
        true,
    )
}

pub(crate) fn run_gba_linked_session_program_load_requests_with_owner_configuration_and_program_updates_and_execution_diagnostics_enabled(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    owned_program_load_requests: Vec<Option<HeadlessOwnedGbaProgramLoadRequest>>,
    program_update_script: HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
    execution_diagnostics_enabled: bool,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    validate_joybus_bootstrap_machine_count(configuration, &joybus_bootstrap)?;
    let mut owned_program_load_requests = owned_program_load_requests;
    joybus_bootstrap.apply_synthesized_program_load_requests(&mut owned_program_load_requests)?;

    let linked_session_driver = HeadlessGbaLinkedSessionDriver::from_machine_count_and_owned_program_load_requests(
        configuration.session_id(),
        configuration.machine_count(),
        &owned_program_load_requests,
    )?;

    run_gba_linked_session_with_driver_and_execution_diagnostics_enabled_and_owner_configuration_and_program_updates(
        configuration,
        linked_session_driver,
        program_update_script,
        cartridge_save_writeback_script,
        input_script,
        joybus_bootstrap,
        joybus_mode_script,
        joybus_host_transfer_script,
        joybus_packet_script,
        execution_diagnostics_enabled,
    )
}

#[cfg(test)]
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
    linked_session_driver: HeadlessGbaLinkedSessionDriver,
    program_update_script: HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_with_driver_and_execution_diagnostics_enabled_and_owner_configuration_and_program_updates(
        configuration,
        linked_session_driver,
        program_update_script,
        cartridge_save_writeback_script,
        input_script,
        joybus_bootstrap,
        joybus_mode_script,
        joybus_host_transfer_script,
        joybus_packet_script,
        true,
    )
}

pub(crate) fn run_gba_linked_session_with_driver_and_execution_diagnostics_enabled_and_owner_configuration_and_program_updates(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    mut linked_session_driver: HeadlessGbaLinkedSessionDriver,
    program_update_script: HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
    execution_diagnostics_enabled: bool,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    linked_session_driver.set_execution_diagnostics_enabled(execution_diagnostics_enabled)?;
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
    let mut owner_step_results = HeadlessGbaLinkedSessionOwnerStepResults::default();
    let initial_machine_media_snapshots = collect_machine_media_snapshots(&linked_session_driver)?;
    run_report.record_completed_frame_publication_batch(None, linked_session_driver.drain_completed_frame_publications());

    let termination = match configuration.run_mode() {
        HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount {
            target_completed_frame_publication_count,
        } => run_until_completed_frame_publication_count_with_scripts(
            &mut linked_session_driver,
            &owner_step_scripts,
            &mut owner_step_cursor,
            &mut run_report,
            &mut owner_step_results,
            configuration.elapsed_cycles_per_step(),
            target_completed_frame_publication_count,
            configuration.max_session_step_count(),
        )?,
        HeadlessGbaLinkedSessionRunMode::UntilVisibleFramePublicationCount {
            target_visible_frame_publication_count,
        } => run_until_visible_frame_publication_count_with_scripts(
            &mut linked_session_driver,
            &owner_step_scripts,
            &mut owner_step_cursor,
            &mut run_report,
            &mut owner_step_results,
            configuration.elapsed_cycles_per_step(),
            target_visible_frame_publication_count,
            configuration.max_session_step_count(),
        )?,
        HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { target_session_step_count } => run_for_session_step_count_with_scripts(
            &mut linked_session_driver,
            &owner_step_scripts,
            &mut owner_step_cursor,
            &mut run_report,
            &mut owner_step_results,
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
            &mut owner_step_results,
            target_pending_joybus_host_work_batch_count,
        )?,
    };

    let topology_summary = linked_session_driver.linked_session().topology_summary();
    let final_machine_media_snapshots = collect_machine_media_snapshots(&linked_session_driver)?;
    let machine_cartridge_save_bytes = collect_machine_cartridge_save_bytes(&linked_session_driver)?;

    Ok(HeadlessGbaLinkedSessionRunOutcome::new(
        topology_summary.session_id(),
        topology_summary.console_handles().len(),
        initial_machine_media_snapshots,
        final_machine_media_snapshots,
        machine_cartridge_save_bytes,
        owner_step_results,
        run_report,
        termination,
    ))
}
