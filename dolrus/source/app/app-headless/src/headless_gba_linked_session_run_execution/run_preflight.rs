use common_errors::DolrusError;
use emulation_gba_machine::GbaMachineBootPath;

use crate::headless_gba_linked_session_cartridge_save_writeback_script::HeadlessGbaLinkedSessionCartridgeSaveWritebackScript;
use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_input_script::HeadlessGbaLinkedSessionInputScript;
use crate::headless_gba_linked_session_joybus_bootstrap::HeadlessGbaLinkedSessionJoybusBootstrap;
use crate::headless_gba_linked_session_joybus_host_transfer_script::HeadlessGbaLinkedSessionJoybusHostTransferScript;
use crate::headless_gba_linked_session_joybus_mode_script::HeadlessGbaLinkedSessionJoybusModeScript;
use crate::headless_gba_linked_session_joybus_packet_script::HeadlessGbaLinkedSessionJoybusPacketScript;
use crate::headless_gba_linked_session_program_update_script::HeadlessGbaLinkedSessionProgramUpdateScript;
use crate::headless_gba_linked_session_runner::HeadlessGbaLinkedSessionRunConfiguration;

pub(super) fn apply_joybus_bootstrap_before_run(
    linked_session_driver: &mut HeadlessGbaLinkedSessionDriver,
    joybus_bootstrap: &HeadlessGbaLinkedSessionJoybusBootstrap,
) -> Result<(), DolrusError> {
    for bootstrap_target in joybus_bootstrap.bootstrap_targets() {
        linked_session_driver
            .step_machine_until_executed_arm7tdmi_instruction_count(bootstrap_target.console_index(), bootstrap_target.instruction_step_count() as u32)?;
    }

    Ok(())
}

pub(super) fn validate_joybus_bootstrap_driver_media(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    joybus_bootstrap: &HeadlessGbaLinkedSessionJoybusBootstrap,
) -> Result<(), DolrusError> {
    for bootstrap_target in joybus_bootstrap.bootstrap_targets() {
        let console_index = bootstrap_target.console_index();
        let Some(machine_load_report) = linked_session_driver.current_machine_load_report(console_index)? else {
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

pub(super) fn validate_driver_matches_run_configuration(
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

pub(super) fn validate_owner_configuration_targets(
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

pub(super) fn validate_joybus_bootstrap_machine_count(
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
