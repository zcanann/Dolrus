use std::thread;

use common_errors::DolrusError;
use emulation_gba_link::GbaGameBoyPlayerJoybusResponse;
use emulation_gba_loader::GbaProgramLoadReport;
use emulation_session_types::SessionId;

use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_driver_reporting::HeadlessGbaLinkedSessionRunReport;
use crate::headless_gba_linked_session_input_script::{HeadlessGbaLinkedSessionInputScript, HeadlessGbaLinkedSessionPressedKeysStep};
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_packet_script::{HeadlessGbaLinkedSessionJoybusPacketScript, HeadlessGbaLinkedSessionJoybusPacketStep};
use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
pub use crate::headless_gba_linked_session_run_outcome::{
    HeadlessGbaLinkedSessionAppliedInputUpdate, HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionDetailedReportEntryView,
    HeadlessGbaLinkedSessionRunOutcome,
};

const DEFAULT_GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT: u32 = 1232 * 160;
const HEADLESS_EMULATION_THREAD_STACK_SIZE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionRunMode {
    UntilCompletedFramePublicationCount { target_completed_frame_publication_count: usize },
    ForSessionStepCount { target_session_step_count: usize },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionRunConfiguration {
    session_id: SessionId,
    machine_count: usize,
    elapsed_cycles_per_step: u32,
    run_mode: HeadlessGbaLinkedSessionRunMode,
}

impl Default for HeadlessGbaLinkedSessionRunConfiguration {
    fn default() -> Self {
        Self {
            session_id: SessionId(0),
            machine_count: 1,
            elapsed_cycles_per_step: DEFAULT_GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT,
            run_mode: HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount {
                target_completed_frame_publication_count: 1,
            },
        }
    }
}

impl HeadlessGbaLinkedSessionRunConfiguration {
    pub const fn session_id(&self) -> SessionId {
        self.session_id
    }

    pub const fn machine_count(&self) -> usize {
        self.machine_count
    }

    pub const fn elapsed_cycles_per_step(&self) -> u32 {
        self.elapsed_cycles_per_step
    }

    pub const fn run_mode(&self) -> HeadlessGbaLinkedSessionRunMode {
        self.run_mode
    }

    pub const fn with_session_id(
        self,
        session_id: SessionId,
    ) -> Self {
        Self { session_id, ..self }
    }

    pub const fn with_machine_count(
        self,
        machine_count: usize,
    ) -> Self {
        Self { machine_count, ..self }
    }

    pub const fn with_elapsed_cycles_per_step(
        self,
        elapsed_cycles_per_step: u32,
    ) -> Self {
        Self {
            elapsed_cycles_per_step,
            ..self
        }
    }

    pub const fn with_target_completed_frame_publication_count(
        self,
        target_completed_frame_publication_count: usize,
    ) -> Self {
        Self {
            run_mode: HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount {
                target_completed_frame_publication_count,
            },
            ..self
        }
    }

    pub const fn with_target_session_step_count(
        self,
        target_session_step_count: usize,
    ) -> Self {
        Self {
            run_mode: HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { target_session_step_count },
            ..self
        }
    }
}

pub fn run_gba_linked_session_on_emulation_thread(
    configuration: HeadlessGbaLinkedSessionRunConfiguration
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    let runner_thread = thread::Builder::new()
        .name("app-headless-gba-runner".to_owned())
        .stack_size(HEADLESS_EMULATION_THREAD_STACK_SIZE_BYTES)
        .spawn(move || run_gba_linked_session(configuration))
        .map_err(|error| DolrusError::new(format!("app-headless could not start the GBA runner thread: {error}")))?;

    runner_thread.join().map_err(join_panic_to_dolrus_error)?
}

pub fn run_gba_linked_session_driver_on_emulation_thread(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    linked_session_driver: HeadlessGbaLinkedSessionDriver,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_driver_on_emulation_thread_with_scripts(
        configuration,
        linked_session_driver,
        HeadlessGbaLinkedSessionInputScript::default(),
        HeadlessGbaLinkedSessionJoybusPacketScript::default(),
    )
}

pub fn run_gba_linked_session_driver_on_emulation_thread_with_input_script(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    linked_session_driver: HeadlessGbaLinkedSessionDriver,
    input_script: HeadlessGbaLinkedSessionInputScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_driver_on_emulation_thread_with_scripts(
        configuration,
        linked_session_driver,
        input_script,
        HeadlessGbaLinkedSessionJoybusPacketScript::default(),
    )
}

pub fn run_gba_linked_session_driver_on_emulation_thread_with_scripts(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    linked_session_driver: HeadlessGbaLinkedSessionDriver,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_driver_on_emulation_thread_with_owner_configuration(
        configuration,
        linked_session_driver,
        input_script,
        HeadlessGbaLinkedSessionJoybusBootstrap::default(),
        joybus_packet_script,
    )
}

pub(crate) fn run_gba_linked_session_driver_on_emulation_thread_with_owner_configuration(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    linked_session_driver: HeadlessGbaLinkedSessionDriver,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    let runner_thread = thread::Builder::new()
        .name("app-headless-gba-runner".to_owned())
        .stack_size(HEADLESS_EMULATION_THREAD_STACK_SIZE_BYTES)
        .spawn(move || {
            run_gba_linked_session_with_driver_and_owner_configuration(
                configuration,
                linked_session_driver,
                input_script,
                joybus_bootstrap,
                joybus_packet_script,
            )
        })
        .map_err(|error| DolrusError::new(format!("app-headless could not start the GBA runner thread: {error}")))?;

    runner_thread.join().map_err(join_panic_to_dolrus_error)?
}

pub(crate) fn run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    owned_program_load_requests: Vec<Option<HeadlessOwnedGbaProgramLoadRequest>>,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    let runner_thread = thread::Builder::new()
        .name("app-headless-gba-runner".to_owned())
        .stack_size(HEADLESS_EMULATION_THREAD_STACK_SIZE_BYTES)
        .spawn(move || {
            let borrowed_program_load_requests = owned_program_load_requests
                .iter()
                .map(|owned_program_load_request| {
                    owned_program_load_request
                        .as_ref()
                        .map(HeadlessOwnedGbaProgramLoadRequest::as_program_load_request)
                })
                .collect::<Vec<_>>();
            let linked_session_driver =
                HeadlessGbaLinkedSessionDriver::from_optional_program_load_requests(configuration.session_id(), &borrowed_program_load_requests)?;

            run_gba_linked_session_with_driver_and_owner_configuration(
                configuration,
                linked_session_driver,
                input_script,
                joybus_bootstrap,
                joybus_packet_script,
            )
        })
        .map_err(|error| DolrusError::new(format!("app-headless could not start the GBA runner thread: {error}")))?;

    runner_thread.join().map_err(join_panic_to_dolrus_error)?
}

fn run_gba_linked_session(configuration: HeadlessGbaLinkedSessionRunConfiguration) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    let linked_session_driver = HeadlessGbaLinkedSessionDriver::new(configuration.session_id(), configuration.machine_count())?;
    run_gba_linked_session_with_driver(configuration, linked_session_driver)
}

fn run_gba_linked_session_with_driver(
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

fn run_gba_linked_session_with_driver_and_input_script(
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

fn run_gba_linked_session_with_driver_and_scripts(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    linked_session_driver: HeadlessGbaLinkedSessionDriver,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_with_driver_and_owner_configuration(
        configuration,
        linked_session_driver,
        input_script,
        HeadlessGbaLinkedSessionJoybusBootstrap::default(),
        joybus_packet_script,
    )
}

fn run_gba_linked_session_with_driver_and_owner_configuration(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    mut linked_session_driver: HeadlessGbaLinkedSessionDriver,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    validate_driver_matches_run_configuration(configuration, &linked_session_driver)?;
    apply_joybus_bootstrap_before_run(&mut linked_session_driver, &joybus_bootstrap)?;

    let mut run_report = HeadlessGbaLinkedSessionRunReport::default();
    let mut applied_input_updates = Vec::new();
    let mut applied_joybus_packet_updates = Vec::new();
    let mut next_input_step_index = 0;
    let mut next_joybus_packet_step_index = 0;
    run_report.record_completed_frame_publication_batch(None, linked_session_driver.drain_completed_frame_publications());

    match configuration.run_mode() {
        HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount {
            target_completed_frame_publication_count,
        } => run_until_completed_frame_publication_count_with_input_script(
            &mut linked_session_driver,
            &input_script,
            &joybus_packet_script,
            &mut next_input_step_index,
            &mut next_joybus_packet_step_index,
            &mut run_report,
            &mut applied_input_updates,
            &mut applied_joybus_packet_updates,
            configuration.elapsed_cycles_per_step(),
            target_completed_frame_publication_count,
        )?,
        HeadlessGbaLinkedSessionRunMode::ForSessionStepCount { target_session_step_count } => run_for_session_step_count_with_input_script(
            &mut linked_session_driver,
            &input_script,
            &joybus_packet_script,
            &mut next_input_step_index,
            &mut next_joybus_packet_step_index,
            &mut run_report,
            &mut applied_input_updates,
            &mut applied_joybus_packet_updates,
            configuration.elapsed_cycles_per_step(),
            target_session_step_count,
        )?,
    }

    let topology_summary = linked_session_driver.linked_session().topology_summary();
    let machine_load_reports = collect_machine_load_reports(&linked_session_driver)?;

    Ok(HeadlessGbaLinkedSessionRunOutcome::new(
        topology_summary.session_id(),
        linked_session_driver
            .linked_session()
            .topology_summary()
            .console_handles()
            .len(),
        machine_load_reports,
        applied_input_updates,
        applied_joybus_packet_updates,
        run_report,
    ))
}

fn apply_joybus_bootstrap_before_run(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_bootstrap: &HeadlessGbaLinkedSessionJoybusBootstrap,
) -> Result<(), DolrusError> {
    for console_index in joybus_bootstrap.console_indexes() {
        linked_session_driver.step_machine_until_executed_arm7tdmi_instruction_count(
            *console_index,
            HeadlessGbaLinkedSessionJoybusBootstrap::boot_instruction_step_count() as u32,
        )?;
    }

    Ok(())
}

fn run_until_completed_frame_publication_count_with_input_script(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    input_script: &HeadlessGbaLinkedSessionInputScript,
    joybus_packet_script: &HeadlessGbaLinkedSessionJoybusPacketScript,
    next_input_step_index: &mut usize,
    next_joybus_packet_step_index: &mut usize,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    applied_input_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedInputUpdate>,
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
        applied_input_updates.extend(apply_input_updates_for_session_step(
            linked_session_driver,
            input_script,
            next_input_step_index,
            run_report.session_step_count(),
        )?);
        applied_joybus_packet_updates.extend(apply_joybus_packet_updates_for_session_step(
            linked_session_driver,
            joybus_packet_script,
            next_joybus_packet_step_index,
            run_report.session_step_count(),
        )?);

        let step_report = linked_session_driver.step(elapsed_cycles_per_step)?;
        if step_report.blocked_on_joybus_host_work() {
            let pending_joybus_host_command_requests = step_report.pending_joybus_host_command_requests().to_vec();
            let serviced_joybus_commands =
                linked_session_driver.service_pending_game_boy_player_joybus_command_batch(pending_joybus_host_command_requests.len())?;
            run_report.record_blocked_on_joybus_host_work(run_report.session_step_count(), pending_joybus_host_command_requests, serviced_joybus_commands);
            continue;
        }

        run_report.record_session_step();
        run_report.record_completed_frame_publication_batch(
            Some(run_report.session_step_count() - 1),
            linked_session_driver.drain_completed_frame_publications(),
        );
    }

    Ok(())
}

fn run_for_session_step_count_with_input_script(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    input_script: &HeadlessGbaLinkedSessionInputScript,
    joybus_packet_script: &HeadlessGbaLinkedSessionJoybusPacketScript,
    next_input_step_index: &mut usize,
    next_joybus_packet_step_index: &mut usize,
    run_report: &mut HeadlessGbaLinkedSessionRunReport,
    applied_input_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedInputUpdate>,
    applied_joybus_packet_updates: &mut Vec<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate>,
    elapsed_cycles_per_step: u32,
    target_session_step_count: usize,
) -> Result<(), DolrusError> {
    while run_report.session_step_count() < target_session_step_count {
        applied_input_updates.extend(apply_input_updates_for_session_step(
            linked_session_driver,
            input_script,
            next_input_step_index,
            run_report.session_step_count(),
        )?);
        applied_joybus_packet_updates.extend(apply_joybus_packet_updates_for_session_step(
            linked_session_driver,
            joybus_packet_script,
            next_joybus_packet_step_index,
            run_report.session_step_count(),
        )?);

        let step_report = linked_session_driver.step(elapsed_cycles_per_step)?;
        if step_report.blocked_on_joybus_host_work() {
            let pending_joybus_host_command_requests = step_report.pending_joybus_host_command_requests().to_vec();
            let serviced_joybus_commands =
                linked_session_driver.service_pending_game_boy_player_joybus_command_batch(pending_joybus_host_command_requests.len())?;
            run_report.record_blocked_on_joybus_host_work(run_report.session_step_count(), pending_joybus_host_command_requests, serviced_joybus_commands);
            continue;
        }

        run_report.record_session_step();
        run_report.record_completed_frame_publication_batch(
            Some(run_report.session_step_count() - 1),
            linked_session_driver.drain_completed_frame_publications(),
        );
    }

    Ok(())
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
    let (command_packet, command_len) = joybus_packet_step.command().encode();
    let (response_packet, response_len) =
        linked_session_driver.execute_game_boy_player_joybus_command_packet(joybus_packet_step.console_index(), &command_packet[..command_len])?;
    let response = GbaGameBoyPlayerJoybusResponse::decode(joybus_packet_step.command(), &response_packet[..response_len])?;

    Ok(HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::new(
        joybus_packet_step.session_step_index(),
        joybus_packet_step.console_index(),
        joybus_packet_step.command(),
        response,
    ))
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

fn collect_machine_load_reports(linked_session_driver: &HeadlessGbaLinkedSessionDriver) -> Result<Vec<Option<GbaProgramLoadReport>>, DolrusError> {
    (0..linked_session_driver
        .linked_session()
        .topology_summary()
        .console_handles()
        .len())
        .map(|console_index| {
            linked_session_driver
                .machine_load_report(console_index)
                .map(|machine_load_report| machine_load_report.cloned())
        })
        .collect()
}

fn join_panic_to_dolrus_error(panic_payload: Box<dyn std::any::Any + Send>) -> DolrusError {
    if let Some(panic_message) = panic_payload.downcast_ref::<String>() {
        return DolrusError::new(format!("app-headless GBA runner thread panicked: {panic_message}"));
    }
    if let Some(panic_message) = panic_payload.downcast_ref::<&str>() {
        return DolrusError::new(format!("app-headless GBA runner thread panicked: {panic_message}"));
    }

    DolrusError::new("app-headless GBA runner thread panicked with a non-string payload")
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
    use emulation_gba_loader::GbaProgramLoadRequest;
    use emulation_session_types::SessionId;

    use super::{
        HeadlessGbaLinkedSessionAppliedInputUpdate, HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionDetailedReportEntryView,
        HeadlessGbaLinkedSessionRunConfiguration, HeadlessGbaLinkedSessionRunMode, run_gba_linked_session,
        run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration, run_gba_linked_session_with_driver,
        run_gba_linked_session_with_driver_and_input_script, run_gba_linked_session_with_driver_and_scripts,
    };
    use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
    use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
    use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
    use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
    use crate::headless_gba_linked_session_program_load_files::HeadlessGbaLinkedSessionProgramLoadFiles;

    #[test]
    fn run_gba_linked_session_returns_frame_details_when_publications_are_requested() {
        let run_outcome = run_gba_linked_session(HeadlessGbaLinkedSessionRunConfiguration::default()).unwrap();

        assert_eq!(run_outcome.session_id(), SessionId(0));
        assert_eq!(run_outcome.attached_console_count(), 1);
        assert_eq!(run_outcome.machine_load_report_count(), 0);
        assert_eq!(run_outcome.applied_input_update_count(), 0);
        assert_eq!(run_outcome.applied_joybus_packet_update_count(), 0);
        assert_eq!(run_outcome.completed_frame_publication_count(), 1);
        assert_eq!(run_outcome.completed_frame_publication_batch_reports().len(), 1);
        assert_eq!(run_outcome.completed_frame_publication_batch_reports()[0].session_step_index(), Some(0));
        assert_eq!(run_outcome.completed_frame_publications().len(), 1);
        assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 0);
        assert_eq!(run_outcome.session_step_count(), 1);
        assert_eq!(run_outcome.first_frame_index(), Some(0));
        assert_eq!(run_outcome.last_frame_index(), Some(0));
        assert_eq!(run_outcome.first_frame_captured_scanline_count(), Some(160));
    }

    #[test]
    fn run_gba_linked_session_allows_zero_publication_targets_without_frame_details() {
        let run_outcome = run_gba_linked_session(HeadlessGbaLinkedSessionRunConfiguration::default().with_target_completed_frame_publication_count(0)).unwrap();

        assert_eq!(run_outcome.session_id(), SessionId(0));
        assert_eq!(run_outcome.attached_console_count(), 1);
        assert_eq!(run_outcome.machine_load_report_count(), 0);
        assert_eq!(run_outcome.applied_input_update_count(), 0);
        assert_eq!(run_outcome.applied_joybus_packet_update_count(), 0);
        assert_eq!(run_outcome.completed_frame_publication_count(), 0);
        assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 0);
        assert_eq!(run_outcome.session_step_count(), 0);
        assert_eq!(run_outcome.first_frame_index(), None);
        assert_eq!(run_outcome.last_frame_index(), None);
        assert_eq!(run_outcome.first_frame_captured_scanline_count(), None);
    }

    #[test]
    fn run_gba_linked_session_respects_fixed_step_batch_mode() {
        let run_outcome = run_gba_linked_session(HeadlessGbaLinkedSessionRunConfiguration::default().with_target_session_step_count(2)).unwrap();

        assert_eq!(run_outcome.session_id(), SessionId(0));
        assert_eq!(run_outcome.attached_console_count(), 1);
        assert_eq!(run_outcome.machine_load_report_count(), 0);
        assert_eq!(run_outcome.applied_input_update_count(), 0);
        assert_eq!(run_outcome.applied_joybus_packet_update_count(), 0);
        assert_eq!(run_outcome.completed_frame_publication_count(), 1);
        assert_eq!(run_outcome.completed_frame_publication_batch_reports().len(), 1);
        assert_eq!(run_outcome.completed_frame_publication_batch_reports()[0].session_step_index(), Some(0));
        assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 0);
        assert_eq!(run_outcome.session_step_count(), 2);
        assert_eq!(run_outcome.first_frame_index(), Some(0));
        assert_eq!(run_outcome.last_frame_index(), Some(0));
        assert_eq!(run_outcome.first_frame_captured_scanline_count(), Some(160));
    }

    #[test]
    fn default_run_configuration_targets_completed_frame_publications() {
        assert_eq!(
            HeadlessGbaLinkedSessionRunConfiguration::default().run_mode(),
            HeadlessGbaLinkedSessionRunMode::UntilCompletedFramePublicationCount {
                target_completed_frame_publication_count: 1,
            }
        );
    }

    #[test]
    fn run_gba_linked_session_with_driver_preserves_per_console_load_reports() {
        std::thread::Builder::new()
            .name("app-headless-gba-runner-load-report-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let session_id = SessionId(91);
                let bios_bytes = vec![0u8; 0x0000_4000];
                let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
                let driver = HeadlessGbaLinkedSessionDriver::from_program_load_requests(
                    session_id,
                    &[
                        GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes),
                        GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes),
                    ],
                )
                .unwrap();
                let run_outcome = run_gba_linked_session_with_driver(
                    HeadlessGbaLinkedSessionRunConfiguration::default()
                        .with_session_id(session_id)
                        .with_machine_count(2)
                        .with_target_completed_frame_publication_count(0),
                    driver,
                )
                .unwrap();

                assert_eq!(run_outcome.session_id(), session_id);
                assert_eq!(run_outcome.attached_console_count(), 2);
                assert_eq!(run_outcome.machine_load_report_count(), 2);
                assert_eq!(run_outcome.applied_input_update_count(), 0);
                assert_eq!(run_outcome.applied_joybus_packet_update_count(), 0);
                assert_eq!(format!("{:?}", run_outcome.machine_load_report(0).unwrap().boot_path()), "Bios");
                assert_eq!(format!("{:?}", run_outcome.machine_load_report(1).unwrap().boot_path()), "Multiboot");
                assert!(
                    run_outcome
                        .machine_load_report(0)
                        .unwrap()
                        .firmware_metadata()
                        .is_some()
                );
                assert!(
                    run_outcome
                        .machine_load_report(1)
                        .unwrap()
                        .cartridge_metadata()
                        .is_none()
                );
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_gba_linked_session_program_load_requests_preserve_mixed_media_boot_precedence() {
        std::thread::Builder::new()
            .name("app-headless-gba-runner-mixed-media-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("runner-mixed-media");
                let console_0_bios_file_path = temporary_directory.join("console-0-bios.bin");
                let console_0_cartridge_rom_file_path = temporary_directory.join("console-0.gba");
                let console_0_multiboot_file_path = temporary_directory.join("console-0.mb");
                let console_1_cartridge_rom_file_path = temporary_directory.join("console-1.gba");
                let console_1_multiboot_file_path = temporary_directory.join("console-1.mb");
                let console_2_multiboot_file_path = temporary_directory.join("console-2.mb");

                fs::write(&console_0_bios_file_path, vec![0u8; 0x0000_4000]).unwrap();
                fs::write(&console_0_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&console_0_multiboot_file_path, 0xE3A0_0001u32.to_le_bytes()).unwrap();
                fs::write(&console_1_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&console_1_multiboot_file_path, 0xE3A0_0002u32.to_le_bytes()).unwrap();
                fs::write(&console_2_multiboot_file_path, 0xE3A0_0003u32.to_le_bytes()).unwrap();

                let session_id = SessionId(104);
                let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(3)
                    .with_target_completed_frame_publication_count(0);
                let owned_program_load_requests = HeadlessGbaLinkedSessionProgramLoadFiles::default()
                    .with_bios_file_path(0, console_0_bios_file_path.display().to_string())
                    .unwrap()
                    .with_cartridge_rom_file_path(0, console_0_cartridge_rom_file_path.display().to_string())
                    .unwrap()
                    .with_multiboot_ewram_payload_file_path(0, console_0_multiboot_file_path.display().to_string())
                    .unwrap()
                    .with_cartridge_rom_file_path(1, console_1_cartridge_rom_file_path.display().to_string())
                    .unwrap()
                    .with_multiboot_ewram_payload_file_path(1, console_1_multiboot_file_path.display().to_string())
                    .unwrap()
                    .with_multiboot_ewram_payload_file_path(2, console_2_multiboot_file_path.display().to_string())
                    .unwrap()
                    .load_program_request_slots(3)
                    .unwrap();

                let run_outcome = run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration(
                    configuration,
                    owned_program_load_requests,
                    HeadlessGbaLinkedSessionInputScript::default(),
                    HeadlessGbaLinkedSessionJoybusBootstrap::default(),
                    HeadlessGbaLinkedSessionJoybusPacketScript::default(),
                )
                .unwrap();

                assert_eq!(run_outcome.machine_load_report_count(), 3);
                assert_eq!(format!("{:?}", run_outcome.machine_load_report(0).unwrap().boot_path()), "Bios");
                assert_eq!(format!("{:?}", run_outcome.machine_load_report(1).unwrap().boot_path()), "SkipBios");
                assert_eq!(format!("{:?}", run_outcome.machine_load_report(2).unwrap().boot_path()), "Multiboot");
                assert!(
                    run_outcome
                        .machine_load_report(0)
                        .unwrap()
                        .firmware_metadata()
                        .is_some()
                );
                assert!(
                    run_outcome
                        .machine_load_report(0)
                        .unwrap()
                        .cartridge_metadata()
                        .is_some()
                );
                assert!(
                    run_outcome
                        .machine_load_report(1)
                        .unwrap()
                        .firmware_metadata()
                        .is_none()
                );
                assert!(
                    run_outcome
                        .machine_load_report(1)
                        .unwrap()
                        .cartridge_metadata()
                        .is_some()
                );
                assert!(
                    run_outcome
                        .machine_load_report(2)
                        .unwrap()
                        .cartridge_metadata()
                        .is_none()
                );

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_gba_linked_session_program_load_requests_preserve_mixed_media_boot_precedence_while_bootstrapping_joybus_for_a_blank_console() {
        std::thread::Builder::new()
            .name("app-headless-gba-runner-mixed-media-joybus-bootstrap-test".to_owned())
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let temporary_directory = create_temporary_media_directory("runner-mixed-media-joybus-bootstrap");
                let console_0_bios_file_path = temporary_directory.join("console-0-bios.bin");
                let console_0_cartridge_rom_file_path = temporary_directory.join("console-0.gba");
                let console_0_multiboot_file_path = temporary_directory.join("console-0.mb");
                let console_1_cartridge_rom_file_path = temporary_directory.join("console-1.gba");
                let console_1_multiboot_file_path = temporary_directory.join("console-1.mb");

                fs::write(&console_0_bios_file_path, vec![0u8; 0x0000_4000]).unwrap();
                fs::write(&console_0_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&console_0_multiboot_file_path, 0xE3A0_0001u32.to_le_bytes()).unwrap();
                fs::write(&console_1_cartridge_rom_file_path, build_test_cartridge_rom(0x0002_0000)).unwrap();
                fs::write(&console_1_multiboot_file_path, 0xE3A0_0002u32.to_le_bytes()).unwrap();

                let session_id = SessionId(108);
                let configuration = HeadlessGbaLinkedSessionRunConfiguration::default()
                    .with_session_id(session_id)
                    .with_machine_count(3)
                    .with_target_session_step_count(1)
                    .with_elapsed_cycles_per_step(0);
                let joybus_bootstrap = HeadlessGbaLinkedSessionJoybusBootstrap::default()
                    .with_console(2)
                    .unwrap();
                let mut owned_program_load_requests = HeadlessGbaLinkedSessionProgramLoadFiles::default()
                    .with_bios_file_path(0, console_0_bios_file_path.display().to_string())
                    .unwrap()
                    .with_cartridge_rom_file_path(0, console_0_cartridge_rom_file_path.display().to_string())
                    .unwrap()
                    .with_multiboot_ewram_payload_file_path(0, console_0_multiboot_file_path.display().to_string())
                    .unwrap()
                    .with_cartridge_rom_file_path(1, console_1_cartridge_rom_file_path.display().to_string())
                    .unwrap()
                    .with_multiboot_ewram_payload_file_path(1, console_1_multiboot_file_path.display().to_string())
                    .unwrap()
                    .load_program_request_slots(3)
                    .unwrap();
                joybus_bootstrap
                    .apply_synthesized_program_load_requests(&mut owned_program_load_requests)
                    .unwrap();

                let run_outcome = run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration(
                    configuration,
                    owned_program_load_requests,
                    HeadlessGbaLinkedSessionInputScript::default(),
                    joybus_bootstrap,
                    HeadlessGbaLinkedSessionJoybusPacketScript::default()
                        .with_joybus_packet_step(2, 0, GbaGameBoyPlayerJoybusCommand::Poll)
                        .unwrap(),
                )
                .unwrap();

                assert_eq!(run_outcome.machine_load_report_count(), 3);
                assert_eq!(format!("{:?}", run_outcome.machine_load_report(0).unwrap().boot_path()), "Bios");
                assert_eq!(format!("{:?}", run_outcome.machine_load_report(1).unwrap().boot_path()), "SkipBios");
                assert_eq!(format!("{:?}", run_outcome.machine_load_report(2).unwrap().boot_path()), "Multiboot");
                assert!(
                    run_outcome
                        .machine_load_report(0)
                        .unwrap()
                        .firmware_metadata()
                        .is_some()
                );
                assert!(
                    run_outcome
                        .machine_load_report(0)
                        .unwrap()
                        .cartridge_metadata()
                        .is_some()
                );
                assert!(
                    run_outcome
                        .machine_load_report(1)
                        .unwrap()
                        .firmware_metadata()
                        .is_none()
                );
                assert!(
                    run_outcome
                        .machine_load_report(1)
                        .unwrap()
                        .cartridge_metadata()
                        .is_some()
                );
                assert!(
                    run_outcome
                        .machine_load_report(2)
                        .unwrap()
                        .firmware_metadata()
                        .is_none()
                );
                assert!(
                    run_outcome
                        .machine_load_report(2)
                        .unwrap()
                        .cartridge_metadata()
                        .is_none()
                );
                assert_eq!(run_outcome.applied_input_update_count(), 0);
                assert_eq!(run_outcome.applied_joybus_packet_update_count(), 1);
                assert_eq!(
                    run_outcome.applied_joybus_packet_updates(),
                    &[HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::new(
                        0,
                        2,
                        GbaGameBoyPlayerJoybusCommand::Poll,
                        GbaGameBoyPlayerJoybusResponse::Status { status: 0x30 },
                    )]
                );
                assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 0);
                assert_eq!(run_outcome.session_step_count(), 1);

                fs::remove_dir_all(&temporary_directory).unwrap();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn run_gba_linked_session_with_driver_rejects_configuration_mismatches() {
        let driver = HeadlessGbaLinkedSessionDriver::new(SessionId(92), 1).unwrap();

        let run_error =
            run_gba_linked_session_with_driver(HeadlessGbaLinkedSessionRunConfiguration::default().with_session_id(SessionId(93)), driver).unwrap_err();

        assert_eq!(
            run_error.message(),
            "app-headless expected linked-session driver session id 93 from the run configuration, but the provided driver uses session id 92"
        );
    }

    #[test]
    fn run_gba_linked_session_with_driver_and_input_script_applies_updates_once_per_successful_step() {
        let session_id = SessionId(97);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
        let input_script = HeadlessGbaLinkedSessionInputScript::default()
            .with_pressed_keys_step(0, 0, 0x0001)
            .unwrap()
            .with_pressed_keys_step(0, 1, 0x0000)
            .unwrap();

        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_key_control(0x4000 | 0x0001)
            .unwrap();

        let run_outcome = run_gba_linked_session_with_driver_and_input_script(
            HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_target_session_step_count(2)
                .with_elapsed_cycles_per_step(0),
            driver,
            input_script,
        )
        .unwrap();

        assert_eq!(run_outcome.applied_input_update_count(), 2);
        assert_eq!(
            run_outcome.applied_input_updates(),
            &[
                HeadlessGbaLinkedSessionAppliedInputUpdate::new(0, 0, 0x0001, true),
                HeadlessGbaLinkedSessionAppliedInputUpdate::new(1, 0, 0x0000, false),
            ]
        );
        assert_eq!(run_outcome.session_step_count(), 2);
    }

    #[test]
    fn run_gba_linked_session_with_driver_and_input_script_does_not_reapply_step_updates_after_blocked_joybus_work() {
        let session_id = SessionId(98);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
        let input_script = HeadlessGbaLinkedSessionInputScript::default()
            .with_pressed_keys_step(0, 0, 0x0001)
            .unwrap();

        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_mode_control(0xC000)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_transmit_data(0x1122_3344)
            .unwrap();

        let run_outcome = run_gba_linked_session_with_driver_and_input_script(
            HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_target_session_step_count(1)
                .with_elapsed_cycles_per_step(0),
            driver,
            input_script,
        )
        .unwrap();

        assert_eq!(run_outcome.applied_input_update_count(), 1);
        assert_eq!(
            run_outcome.applied_input_updates(),
            &[HeadlessGbaLinkedSessionAppliedInputUpdate::new(
                0, 0, 0x0001, false
            )]
        );
        assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 1);
        assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
        assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_request_count(), 1);
        assert_eq!(
            run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0].game_boy_player_joybus_command(),
            GbaGameBoyPlayerJoybusCommand::Transfer
        );
        assert_eq!(
            run_outcome.blocked_joybus_host_work_reports()[0]
                .serviced_joybus_commands()
                .len(),
            1
        );
        assert_eq!(run_outcome.session_step_count(), 1);
    }

    #[test]
    fn run_gba_linked_session_with_driver_and_scripts_applies_joybus_packets_once_per_successful_step() {
        let session_id = SessionId(99);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
        let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
            .with_joybus_packet_step(0, 0, GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 })
            .unwrap()
            .with_joybus_packet_step(0, 1, GbaGameBoyPlayerJoybusCommand::Poll)
            .unwrap();

        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_mode_control(0xC000)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_control(0x0040)
            .unwrap();

        let run_outcome = run_gba_linked_session_with_driver_and_scripts(
            HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_target_session_step_count(2)
                .with_elapsed_cycles_per_step(0),
            driver,
            HeadlessGbaLinkedSessionInputScript::default(),
            joybus_packet_script,
        )
        .unwrap();

        assert_eq!(run_outcome.applied_input_update_count(), 0);
        assert_eq!(run_outcome.applied_joybus_packet_update_count(), 2);
        assert_eq!(
            run_outcome.applied_joybus_packet_updates(),
            &[
                HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::new(
                    0,
                    0,
                    GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 },
                    GbaGameBoyPlayerJoybusResponse::ReceiveStatus { status: 0x02 },
                ),
                HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::new(
                    1,
                    0,
                    GbaGameBoyPlayerJoybusCommand::Poll,
                    GbaGameBoyPlayerJoybusResponse::Status { status: 0x02 },
                ),
            ]
        );
        assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 0);
        assert_eq!(run_outcome.session_step_count(), 2);
    }

    #[test]
    fn run_gba_linked_session_with_driver_and_scripts_does_not_reapply_joybus_packets_after_blocked_host_work() {
        let session_id = SessionId(100);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
        let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
            .with_joybus_packet_step(0, 0, GbaGameBoyPlayerJoybusCommand::Poll)
            .unwrap();

        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_mode_control(0xC000)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_transmit_data(0x1122_3344)
            .unwrap();

        let run_outcome = run_gba_linked_session_with_driver_and_scripts(
            HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_target_session_step_count(1)
                .with_elapsed_cycles_per_step(0),
            driver,
            HeadlessGbaLinkedSessionInputScript::default(),
            joybus_packet_script,
        )
        .unwrap();

        assert_eq!(run_outcome.applied_input_update_count(), 0);
        assert_eq!(run_outcome.applied_joybus_packet_update_count(), 1);
        assert_eq!(
            run_outcome.applied_joybus_packet_updates(),
            &[HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::new(
                0,
                0,
                GbaGameBoyPlayerJoybusCommand::Poll,
                GbaGameBoyPlayerJoybusResponse::Status { status: 0x08 },
            )]
        );
        assert_eq!(run_outcome.blocked_joybus_host_work_reports().len(), 1);
        assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].session_step_index(), 0);
        assert_eq!(run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_request_count(), 1);
        assert_eq!(
            run_outcome.blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0].game_boy_player_joybus_command(),
            GbaGameBoyPlayerJoybusCommand::Transfer
        );
        assert_eq!(
            run_outcome.blocked_joybus_host_work_reports()[0]
                .serviced_joybus_commands()
                .len(),
            1
        );
        assert_eq!(run_outcome.session_step_count(), 1);
    }

    #[test]
    fn run_outcome_exposes_pre_run_frame_publication_batches_outside_session_step_timelines() {
        let session_id = SessionId(101);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();

        let step_report = driver.step(1232 * 160).unwrap();
        let run_outcome = run_gba_linked_session_with_driver(
            HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_target_completed_frame_publication_count(1),
            driver,
        )
        .unwrap();

        assert!(!step_report.blocked_on_joybus_host_work());
        assert_eq!(step_report.completed_frame_publication_count(), 1);
        assert_eq!(run_outcome.session_step_count(), 0);
        assert_eq!(
            run_outcome
                .pre_run_completed_frame_publication_batch_reports()
                .len(),
            1
        );
        assert_eq!(run_outcome.pre_run_completed_frame_publication_batch_reports()[0].session_step_index(), None);
        assert_eq!(
            run_outcome.pre_run_completed_frame_publication_batch_reports()[0].completed_frame_publication_count(),
            1
        );
        assert!(run_outcome.session_step_timeline_views().is_empty());
    }

    #[test]
    fn session_step_timeline_views_group_owner_reports_by_session_step() {
        let session_id = SessionId(102);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
        let input_script = HeadlessGbaLinkedSessionInputScript::default()
            .with_pressed_keys_step(0, 0, 0x0001)
            .unwrap();
        let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
            .with_joybus_packet_step(0, 0, GbaGameBoyPlayerJoybusCommand::Poll)
            .unwrap();

        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_mode_control(0xC000)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_transmit_data(0x1122_3344)
            .unwrap();

        let run_outcome = run_gba_linked_session_with_driver_and_scripts(
            HeadlessGbaLinkedSessionRunConfiguration::default().with_session_id(session_id),
            driver,
            input_script,
            joybus_packet_script,
        )
        .unwrap();
        let session_step_timeline_views = run_outcome.session_step_timeline_views();

        assert!(
            run_outcome
                .pre_run_completed_frame_publication_batch_reports()
                .is_empty()
        );
        assert_eq!(session_step_timeline_views.len(), 1);
        assert_eq!(session_step_timeline_views[0].session_step_index(), 0);
        assert_eq!(
            session_step_timeline_views[0].applied_input_updates(),
            &[HeadlessGbaLinkedSessionAppliedInputUpdate::new(
                0, 0, 0x0001, false
            )]
        );
        assert_eq!(
            session_step_timeline_views[0].applied_joybus_packet_updates(),
            &[HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::new(
                0,
                0,
                GbaGameBoyPlayerJoybusCommand::Poll,
                GbaGameBoyPlayerJoybusResponse::Status { status: 0x08 },
            )]
        );
        assert_eq!(
            session_step_timeline_views[0]
                .blocked_joybus_host_work_reports()
                .len(),
            1
        );
        assert_eq!(session_step_timeline_views[0].blocked_joybus_host_work_reports()[0].session_step_index(), 0);
        assert_eq!(
            session_step_timeline_views[0].blocked_joybus_host_work_reports()[0].pending_joybus_host_command_requests()[0].game_boy_player_joybus_command(),
            GbaGameBoyPlayerJoybusCommand::Transfer
        );
        assert_eq!(
            session_step_timeline_views[0].blocked_joybus_host_work_reports()[0]
                .serviced_joybus_commands()
                .len(),
            1
        );
        assert_eq!(
            session_step_timeline_views[0].blocked_joybus_host_work_reports()[0].serviced_joybus_commands()[0].response(),
            &GbaGameBoyPlayerJoybusResponse::TransferData {
                transmit_data: 0x1122_3344,
                status: 0x08,
            }
        );
        assert_eq!(
            session_step_timeline_views[0]
                .completed_frame_publication_batch_reports()
                .len(),
            1
        );
        assert_eq!(
            session_step_timeline_views[0].completed_frame_publication_batch_reports()[0].session_step_index(),
            Some(0)
        );
        assert_eq!(
            session_step_timeline_views[0].completed_frame_publication_batch_reports()[0].completed_frame_publication_count(),
            1
        );
    }

    #[test]
    fn detailed_report_entry_views_flatten_pre_run_and_session_step_reports_in_formatter_order() {
        let session_id = SessionId(103);
        let mut driver = HeadlessGbaLinkedSessionDriver::new(session_id, 1).unwrap();
        let input_script = HeadlessGbaLinkedSessionInputScript::default()
            .with_pressed_keys_step(0, 0, 0x0001)
            .unwrap();
        let joybus_packet_script = HeadlessGbaLinkedSessionJoybusPacketScript::default()
            .with_joybus_packet_step(0, 0, GbaGameBoyPlayerJoybusCommand::Poll)
            .unwrap();

        let pre_run_step_report = driver.step(1232 * 160).unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_mode_control(0xC000)
            .unwrap();
        driver
            .linked_session_mut()
            .machine_mut(0)
            .unwrap()
            .write_serial_joybus_transmit_data(0x1122_3344)
            .unwrap();

        let run_outcome = run_gba_linked_session_with_driver_and_scripts(
            HeadlessGbaLinkedSessionRunConfiguration::default()
                .with_session_id(session_id)
                .with_target_completed_frame_publication_count(2),
            driver,
            input_script,
            joybus_packet_script,
        )
        .unwrap();
        let detailed_report_entry_views = run_outcome.detailed_report_entry_views();
        let detailed_report_entry_summary = detailed_report_entry_views
            .iter()
            .map(|detailed_report_entry_view| match detailed_report_entry_view {
                HeadlessGbaLinkedSessionDetailedReportEntryView::MachineLoadReport { console_index, .. } => format!("load:{console_index}"),
                HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedInputUpdate(applied_input_update) => {
                    format!("input:{}:{}", applied_input_update.session_step_index(), applied_input_update.console_index())
                }
                HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedJoybusPacketUpdate(applied_joybus_packet_update) => format!(
                    "packet:{}:{}",
                    applied_joybus_packet_update.session_step_index(),
                    applied_joybus_packet_update.console_index()
                ),
                HeadlessGbaLinkedSessionDetailedReportEntryView::BlockedJoybusHostWorkReport(blocked_joybus_host_work_report) => format!(
                    "blocked:{}:{}",
                    blocked_joybus_host_work_report.session_step_index(),
                    blocked_joybus_host_work_report.pending_joybus_host_command_request_count()
                ),
                HeadlessGbaLinkedSessionDetailedReportEntryView::CompletedFramePublicationBatchReport(completed_frame_publication_batch_report) => format!(
                    "frame:{:?}:{}",
                    completed_frame_publication_batch_report.session_step_index(),
                    completed_frame_publication_batch_report.completed_frame_publication_count()
                ),
            })
            .collect::<Vec<_>>();

        assert!(!pre_run_step_report.blocked_on_joybus_host_work());
        assert_eq!(pre_run_step_report.completed_frame_publication_count(), 1);
        assert_eq!(detailed_report_entry_views.len(), 5);
        assert_eq!(
            detailed_report_entry_summary,
            vec![
                "frame:None:1",
                "input:0:0",
                "packet:0:0",
                "blocked:0:1",
                "frame:Some(1):1",
            ]
        );
    }

    fn create_temporary_media_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_directory = std::env::temp_dir().join(format!("dolrus-app-headless-runner-{test_name}-{}-{unique_suffix}", std::process::id()));

        if temporary_directory.exists() {
            fs::remove_dir_all(&temporary_directory).unwrap();
        }
        fs::create_dir_all(&temporary_directory).unwrap();

        temporary_directory
    }

    fn build_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
        let mut rom_bytes = vec![0xFF; rom_byte_count];

        rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
        rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
        rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
        rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
        rom_bytes[0x00B2] = 0x96;
        rom_bytes[0x00B3] = 0x00;
        rom_bytes[0x00B4] = 0x00;
        rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
        rom_bytes[0x00BC] = 3;
        rom_bytes[0x00BD] = compute_test_cartridge_complement_check(&rom_bytes);

        rom_bytes
    }

    fn compute_test_cartridge_complement_check(rom_bytes: &[u8]) -> u8 {
        let header_sum = rom_bytes[0x00A0..=0x00BC]
            .iter()
            .fold(0u8, |running_sum, byte_value| running_sum.wrapping_add(*byte_value));

        0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
    }
}
