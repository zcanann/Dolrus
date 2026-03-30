use std::thread;

use common_errors::DolrusError;
use emulation_session_types::SessionId;

pub use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;
pub use crate::headless_gba_linked_session_applied_joybus_host_transfer_update::{
    HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate,
};
pub use crate::headless_gba_linked_session_applied_joybus_mode_update::{
    HeadlessGbaLinkedSessionAppliedJoybusModeUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate,
};
pub use crate::headless_gba_linked_session_applied_joybus_packet_update::{
    HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate,
};
pub use crate::headless_gba_linked_session_applied_program_update::{
    HeadlessGbaLinkedSessionAppliedProgramClearUpdate, HeadlessGbaLinkedSessionAppliedProgramLoadUpdate, HeadlessGbaLinkedSessionAppliedProgramUpdate,
};
use crate::headless_gba_linked_session_cartridge_save_writeback_script::HeadlessGbaLinkedSessionCartridgeSaveWritebackScript;
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
pub use crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionFinalMachineMediaView;
use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
pub use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;
use crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateScript;
pub(crate) use crate::headless_gba_linked_session_run_execution::{
    run_gba_linked_session, run_gba_linked_session_program_load_requests, run_gba_linked_session_program_load_requests_with_owner_configuration,
    run_gba_linked_session_program_load_requests_with_owner_configuration_and_program_updates, run_gba_linked_session_with_driver,
    run_gba_linked_session_with_driver_and_input_script, run_gba_linked_session_with_driver_and_owner_configuration,
    run_gba_linked_session_with_driver_and_owner_configuration_and_program_updates, run_gba_linked_session_with_driver_and_scripts,
    run_gba_linked_session_with_owner_configuration, run_gba_linked_session_with_owner_configuration_and_program_updates,
};
pub use crate::headless_gba_linked_session_run_outcome::HeadlessGbaLinkedSessionRunOutcome;

const DEFAULT_GBA_COMPLETED_FRAME_HANDOFF_CYCLE_COUNT: u32 = 1232 * 160;
const HEADLESS_EMULATION_THREAD_STACK_SIZE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionRunMode {
    UntilCompletedFramePublicationCount { target_completed_frame_publication_count: usize },
    ForSessionStepCount { target_session_step_count: usize },
    UntilPendingJoybusHostWorkBatchCount { target_pending_joybus_host_work_batch_count: usize },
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

    pub const fn with_pending_joybus_host_work_wait(self) -> Self {
        self.with_target_pending_joybus_host_work_batch_count(1)
    }

    pub const fn with_target_pending_joybus_host_work_batch_count(
        self,
        target_pending_joybus_host_work_batch_count: usize,
    ) -> Self {
        Self {
            run_mode: HeadlessGbaLinkedSessionRunMode::UntilPendingJoybusHostWorkBatchCount {
                target_pending_joybus_host_work_batch_count,
            },
            ..self
        }
    }
}

fn run_on_gba_emulation_thread<RunOperation>(run_operation: RunOperation) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError>
where
    RunOperation: FnOnce() -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> + Send + 'static,
{
    let runner_thread = thread::Builder::new()
        .name("app-headless-gba-runner".to_owned())
        .stack_size(HEADLESS_EMULATION_THREAD_STACK_SIZE_BYTES)
        .spawn(run_operation)
        .map_err(|error| DolrusError::new(format!("app-headless could not start the GBA runner thread: {error}")))?;

    runner_thread.join().map_err(join_panic_to_dolrus_error)?
}

pub fn run_gba_linked_session_on_emulation_thread(
    configuration: HeadlessGbaLinkedSessionRunConfiguration
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_on_gba_emulation_thread(move || run_gba_linked_session(configuration))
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
    run_gba_linked_session_driver_on_emulation_thread_with_owner_configuration_and_program_updates(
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

#[allow(dead_code)]
pub(crate) fn run_gba_linked_session_driver_on_emulation_thread_with_owner_configuration(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    linked_session_driver: HeadlessGbaLinkedSessionDriver,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_driver_on_emulation_thread_with_owner_configuration_and_program_updates(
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

pub(crate) fn run_gba_linked_session_driver_on_emulation_thread_with_owner_configuration_and_program_updates(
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
    run_on_gba_emulation_thread(move || {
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
    })
}

#[allow(dead_code)]
pub(crate) fn run_gba_linked_session_on_emulation_thread_with_owner_configuration(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_on_emulation_thread_with_owner_configuration_and_program_updates(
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

pub(crate) fn run_gba_linked_session_on_emulation_thread_with_owner_configuration_and_program_updates(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    program_update_script: HeadlessGbaLinkedSessionProgramUpdateScript,
    cartridge_save_writeback_script: HeadlessGbaLinkedSessionCartridgeSaveWritebackScript,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_on_gba_emulation_thread(move || {
        run_gba_linked_session_with_owner_configuration_and_program_updates(
            configuration,
            program_update_script,
            cartridge_save_writeback_script,
            input_script,
            joybus_bootstrap,
            joybus_mode_script,
            joybus_host_transfer_script,
            joybus_packet_script,
        )
    })
}

pub(crate) fn run_gba_linked_session_program_load_requests_on_emulation_thread(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    owned_program_load_requests: Vec<Option<HeadlessOwnedGbaProgramLoadRequest>>,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_on_gba_emulation_thread(move || run_gba_linked_session_program_load_requests(configuration, owned_program_load_requests))
}

pub(crate) fn run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration(
    configuration: HeadlessGbaLinkedSessionRunConfiguration,
    owned_program_load_requests: Vec<Option<HeadlessOwnedGbaProgramLoadRequest>>,
    input_script: HeadlessGbaLinkedSessionInputScript,
    joybus_bootstrap: HeadlessGbaLinkedSessionJoybusBootstrap,
    joybus_mode_script: HeadlessGbaLinkedSessionJoybusModeScript,
    joybus_host_transfer_script: HeadlessGbaLinkedSessionJoybusHostTransferScript,
    joybus_packet_script: HeadlessGbaLinkedSessionJoybusPacketScript,
) -> Result<HeadlessGbaLinkedSessionRunOutcome, DolrusError> {
    run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration_and_program_updates(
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

pub(crate) fn run_gba_linked_session_program_load_requests_on_emulation_thread_with_owner_configuration_and_program_updates(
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
    run_on_gba_emulation_thread(move || {
        run_gba_linked_session_program_load_requests_with_owner_configuration_and_program_updates(
            configuration,
            owned_program_load_requests,
            program_update_script,
            cartridge_save_writeback_script,
            input_script,
            joybus_bootstrap,
            joybus_mode_script,
            joybus_host_transfer_script,
            joybus_packet_script,
        )
    })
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
#[path = "headless_gba_linked_session_runner_tests.rs"]
mod tests;
