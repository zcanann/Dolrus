use common_errors::DolrusError;
use emulation_gba_link::GbaGameBoyPlayerJoybusResponse;

use crate::headless_gba_linked_session_applied_joybus_host_transfer_update::{
    HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate,
};
use crate::headless_gba_linked_session_applied_joybus_mode_update::{
    HeadlessGbaLinkedSessionAppliedJoybusModeUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate,
};
use crate::headless_gba_linked_session_applied_joybus_packet_update::{
    HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate,
};
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferStep;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeStep;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketStep;

pub(crate) fn apply_joybus_mode_step_to_driver(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_mode_step: HeadlessGbaLinkedSessionJoybusModeStep,
) -> Result<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate, DolrusError> {
    let session_step_index = joybus_mode_step.session_step_index();
    let console_index = joybus_mode_step.console_index();
    let joybus_control = joybus_mode_step.joybus_control();
    let joybus_status = joybus_mode_step.joybus_status();

    match joybus_mode_step {
        HeadlessGbaLinkedSessionJoybusModeStep::GameBoyPlayer(_) => {
            linked_session_driver
                .prime_game_boy_player_joybus_mode(console_index, joybus_control, joybus_status)
                .map_err(|error| map_joybus_mode_step_error(error, console_index, session_step_index))?;

            Ok(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate::new(session_step_index, console_index, joybus_control, joybus_status).into())
        }
    }
}

pub(crate) fn apply_joybus_host_transfer_step_to_driver(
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
            linked_session_driver
                .prime_game_boy_player_joybus_host_transfer_request(console_index, joybus_control, joybus_status, joybus_transmit_data)
                .map_err(|error| map_joybus_host_transfer_step_error(error, console_index, session_step_index))?;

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

pub(crate) fn apply_joybus_packet_step_to_driver(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_packet_step: HeadlessGbaLinkedSessionJoybusPacketStep,
) -> Result<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, DolrusError> {
    match joybus_packet_step {
        HeadlessGbaLinkedSessionJoybusPacketStep::GameBoyPlayer(game_boy_player_packet_step) => {
            let (command_packet, command_len) = game_boy_player_packet_step.command().encode();
            let (response_packet, response_len) = linked_session_driver
                .execute_joybus_command_packet(game_boy_player_packet_step.console_index(), &command_packet[..command_len])
                .map_err(|error| {
                    map_joybus_packet_step_error(
                        error,
                        game_boy_player_packet_step.console_index(),
                        game_boy_player_packet_step.session_step_index(),
                    )
                })?;
            let response = GbaGameBoyPlayerJoybusResponse::decode(game_boy_player_packet_step.command(), &response_packet[..response_len])?;

            Ok(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate::new(
                game_boy_player_packet_step.session_step_index(),
                game_boy_player_packet_step.console_index(),
                game_boy_player_packet_step.command(),
                response,
            )
            .into())
        }
    }
}

fn map_joybus_mode_step_error(
    error: DolrusError,
    console_index: usize,
    session_step_index: usize,
) -> DolrusError {
    if error
        .message()
        .starts_with("gba linked session cannot rewrite Game Boy Player JoyBus mode")
    {
        return DolrusError::new(format!(
            "app-headless cannot apply --joybus-mode-step for GBA console {console_index} at session step {session_step_index} while a pending JoyBus host command remains blocked"
        ));
    }

    error
}

fn map_joybus_host_transfer_step_error(
    error: DolrusError,
    console_index: usize,
    session_step_index: usize,
) -> DolrusError {
    if error
        .message()
        .starts_with("gba linked session cannot replace Game Boy Player JoyBus host work")
    {
        return DolrusError::new(format!(
            "app-headless cannot apply --joybus-host-transfer-step for GBA console {console_index} at session step {session_step_index} while a pending JoyBus host command remains blocked"
        ));
    }

    error
}

fn map_joybus_packet_step_error(
    error: DolrusError,
    console_index: usize,
    session_step_index: usize,
) -> DolrusError {
    if error
        .message()
        .starts_with("gba serial joybus commands require JoyBus mode")
    {
        return DolrusError::new(format!(
            "app-headless expected GBA console {console_index} to already be in JoyBus mode before session step {session_step_index} when --joybus-packet-step was configured"
        ));
    }

    if error
        .message()
        .starts_with("gba linked session cannot execute a direct Game Boy Player JoyBus command")
    {
        return DolrusError::new(format!(
            "app-headless cannot apply --joybus-packet-step for GBA console {console_index} at session step {session_step_index} while a pending JoyBus host command remains blocked"
        ));
    }

    error
}

#[cfg(test)]
mod tests {
    use emulation_gba_link::GbaGameBoyPlayerJoybusCommand;
    use emulation_session_types::SessionId;

    use super::{apply_joybus_host_transfer_step_to_driver, apply_joybus_mode_step_to_driver, apply_joybus_packet_step_to_driver};
    use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
    use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep;
    use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep;
    use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep;

    #[test]
    fn apply_joybus_mode_step_to_driver_maps_blocked_host_work_errors() {
        let mut linked_session_driver = HeadlessGbaLinkedSessionDriver::new(SessionId(0), 1).unwrap();
        linked_session_driver
            .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
            .unwrap();

        let error = apply_joybus_mode_step_to_driver(
            &mut linked_session_driver,
            HeadlessGbaLinkedSessionGameBoyPlayerJoybusModeStep::new(0, 0, 0x0040, 0x0030).into(),
        )
        .unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless cannot apply --joybus-mode-step for GBA console 0 at session step 0 while a pending JoyBus host command remains blocked"
        );
    }

    #[test]
    fn apply_joybus_host_transfer_step_to_driver_maps_blocked_host_work_errors() {
        let mut linked_session_driver = HeadlessGbaLinkedSessionDriver::new(SessionId(0), 1).unwrap();
        linked_session_driver
            .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
            .unwrap();

        let error = apply_joybus_host_transfer_step_to_driver(
            &mut linked_session_driver,
            HeadlessGbaLinkedSessionGameBoyPlayerJoybusHostTransferStep::new(0, 0, 0x0040, 0x0030, 0x5566_7788).into(),
        )
        .unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless cannot apply --joybus-host-transfer-step for GBA console 0 at session step 0 while a pending JoyBus host command remains blocked"
        );
    }

    #[test]
    fn apply_joybus_packet_step_to_driver_maps_missing_mode_errors() {
        let mut linked_session_driver = HeadlessGbaLinkedSessionDriver::new(SessionId(0), 1).unwrap();

        let error = apply_joybus_packet_step_to_driver(
            &mut linked_session_driver,
            HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep::new(0, 0, GbaGameBoyPlayerJoybusCommand::Poll).into(),
        )
        .unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless expected GBA console 0 to already be in JoyBus mode before session step 0 when --joybus-packet-step was configured"
        );
    }

    #[test]
    fn apply_joybus_packet_step_to_driver_maps_blocked_host_work_errors() {
        let mut linked_session_driver = HeadlessGbaLinkedSessionDriver::new(SessionId(0), 1).unwrap();
        linked_session_driver
            .prime_game_boy_player_joybus_host_transfer_request(0, 0x0040, 0x0030, 0x1122_3344)
            .unwrap();

        let error = apply_joybus_packet_step_to_driver(
            &mut linked_session_driver,
            HeadlessGbaLinkedSessionGameBoyPlayerJoybusPacketStep::new(0, 0, GbaGameBoyPlayerJoybusCommand::Transfer).into(),
        )
        .unwrap_err();

        assert_eq!(
            error.message(),
            "app-headless cannot apply --joybus-packet-step for GBA console 0 at session step 0 while a pending JoyBus host command remains blocked"
        );
    }
}
