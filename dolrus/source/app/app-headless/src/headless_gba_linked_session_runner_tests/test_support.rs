use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use common_errors::DolrusError;
use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};

use crate::headless_gba_linked_session_driver_reporting::{
    HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest, HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest,
    HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand, HeadlessGbaLinkedSessionServicedJoybusCommand,
};
use crate::headless_gba_linked_session_joybus_bootstrap::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget, HeadlessGbaLinkedSessionJoybusBootstrapTarget,
};
use crate::headless_gba_linked_session_joybus_host_transfer_script::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep, HeadlessGbaLinkedSessionJoybusHostTransferScript,
    HeadlessGbaLinkedSessionJoybusHostTransferStep,
};
use crate::headless_gba_linked_session_joybus_mode_script::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep, HeadlessGbaLinkedSessionJoybusModeScript, HeadlessGbaLinkedSessionJoybusModeStep,
};
use crate::headless_gba_linked_session_joybus_packet_script::{
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep, HeadlessGbaLinkedSessionJoybusPacketScript, HeadlessGbaLinkedSessionJoybusPacketStep,
};
use crate::headless_gba_linked_session_runner::{
    HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate, HeadlessGbaLinkedSessionAppliedJoybusModeUpdate,
    HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate,
    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate,
};

pub(super) fn create_temporary_media_directory(test_name: &str) -> PathBuf {
    let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let temporary_directory = std::env::temp_dir().join(format!("dolrus-app-headless-runner-{test_name}-{}-{unique_suffix}", std::process::id()));

    if temporary_directory.exists() {
        fs::remove_dir_all(&temporary_directory).unwrap();
    }
    fs::create_dir_all(&temporary_directory).unwrap();

    temporary_directory
}

pub(super) fn expect_game_boy_player_blocked_request(
    blocked_request: HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest
) -> HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest {
    match blocked_request {
        emulation_session_orchestrator::GbaLinkedSessionJoybusHostCommandRequest::GameBoyPlayer(blocked_request) => blocked_request,
    }
}

pub(super) fn expect_game_boy_player_serviced_command(
    serviced_command: HeadlessGbaLinkedSessionServicedJoybusCommand
) -> HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand {
    match serviced_command {
        HeadlessGbaLinkedSessionServicedJoybusCommand::GameBoyPlayer(serviced_command) => serviced_command,
    }
}

pub(super) trait HeadlessGbaLinkedSessionJoybusPacketScriptTestExt {
    fn with_joybus_packet_step(
        self,
        console_index: usize,
        session_step_index: usize,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> Result<Self, DolrusError>
    where
        Self: Sized;
}

impl HeadlessGbaLinkedSessionJoybusPacketScriptTestExt for HeadlessGbaLinkedSessionJoybusPacketScript {
    fn with_joybus_packet_step(
        self,
        console_index: usize,
        session_step_index: usize,
        command: GbaGameBoyPlayerJoybusCommand,
    ) -> Result<Self, DolrusError> {
        self.with_packet_step(game_boy_player_packet_step(console_index, session_step_index, command))
    }
}

pub(super) trait HeadlessGbaLinkedSessionJoybusModeScriptTestExt {
    fn with_joybus_mode_step(
        self,
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
    ) -> Result<Self, DolrusError>
    where
        Self: Sized;
}

impl HeadlessGbaLinkedSessionJoybusModeScriptTestExt for HeadlessGbaLinkedSessionJoybusModeScript {
    fn with_joybus_mode_step(
        self,
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
    ) -> Result<Self, DolrusError> {
        self.with_mode_step(game_boy_player_mode_step(console_index, session_step_index, joybus_control, joybus_status))
    }
}

pub(super) trait HeadlessGbaLinkedSessionJoybusHostTransferScriptTestExt {
    fn with_joybus_host_transfer_step(
        self,
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
        joybus_transmit_data: u32,
    ) -> Result<Self, DolrusError>
    where
        Self: Sized;
}

impl HeadlessGbaLinkedSessionJoybusHostTransferScriptTestExt for HeadlessGbaLinkedSessionJoybusHostTransferScript {
    fn with_joybus_host_transfer_step(
        self,
        console_index: usize,
        session_step_index: usize,
        joybus_control: u16,
        joybus_status: u16,
        joybus_transmit_data: u32,
    ) -> Result<Self, DolrusError> {
        self.with_host_transfer_step(game_boy_player_host_transfer_step(
            console_index,
            session_step_index,
            joybus_control,
            joybus_status,
            joybus_transmit_data,
        ))
    }
}

pub(super) fn game_boy_player_packet_step(
    console_index: usize,
    session_step_index: usize,
    command: GbaGameBoyPlayerJoybusCommand,
) -> HeadlessGbaLinkedSessionJoybusPacketStep {
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep::new(console_index, session_step_index, command).into()
}

pub(super) fn game_boy_player_mode_step(
    console_index: usize,
    session_step_index: usize,
    joybus_control: u16,
    joybus_status: u16,
) -> HeadlessGbaLinkedSessionJoybusModeStep {
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep::new(console_index, session_step_index, joybus_control, joybus_status).into()
}

pub(super) fn game_boy_player_host_transfer_step(
    console_index: usize,
    session_step_index: usize,
    joybus_control: u16,
    joybus_status: u16,
    joybus_transmit_data: u32,
) -> HeadlessGbaLinkedSessionJoybusHostTransferStep {
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep::new(console_index, session_step_index, joybus_control, joybus_status, joybus_transmit_data)
        .into()
}

pub(super) fn game_boy_player_bootstrap_target(console_index: usize) -> HeadlessGbaLinkedSessionJoybusBootstrapTarget {
    HeadlessGbaLinkedSessionGameBoyPlayerJoybusBootstrapTarget::new(console_index).into()
}

pub(super) fn game_boy_player_applied_joybus_packet_update(
    session_step_index: usize,
    console_index: usize,
    command: GbaGameBoyPlayerJoybusCommand,
    response: GbaGameBoyPlayerJoybusResponse,
) -> HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate {
    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate::new(session_step_index, console_index, command, response).into()
}

pub(super) fn game_boy_player_applied_joybus_mode_update(
    session_step_index: usize,
    console_index: usize,
    joybus_control: u16,
    joybus_status: u16,
) -> HeadlessGbaLinkedSessionAppliedJoybusModeUpdate {
    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate::new(session_step_index, console_index, joybus_control, joybus_status).into()
}

pub(super) fn game_boy_player_applied_joybus_host_transfer_update(
    session_step_index: usize,
    console_index: usize,
    joybus_control: u16,
    joybus_status: u16,
    joybus_transmit_data: u32,
) -> HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate {
    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate::new(
        session_step_index,
        console_index,
        joybus_control,
        joybus_status,
        joybus_transmit_data,
    )
    .into()
}
