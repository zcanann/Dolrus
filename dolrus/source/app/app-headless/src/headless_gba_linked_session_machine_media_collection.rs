use common_errors::DolrusError;

use crate::headless_gba_linked_session_driver::HeadlessGbaLinkedSessionDriver;
use crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionMachineMediaSnapshot;

pub(crate) fn collect_machine_media_snapshot(
    linked_session_driver: &HeadlessGbaLinkedSessionDriver,
    console_index: usize,
) -> Result<HeadlessGbaLinkedSessionMachineMediaSnapshot, DolrusError> {
    let machine = linked_session_driver.linked_session().machine(console_index)?;
    let recent_hle_software_interrupt_state = machine.recent_hle_software_interrupt_state()?;

    Ok(HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
        linked_session_driver.current_machine_load_report(console_index)?,
        linked_session_driver.machine_media_provenance(console_index)?,
        linked_session_driver
            .machine_cartridge_rom_source_path(console_index)?
            .map(ToOwned::to_owned),
    )
    .with_display_state(Some(machine.display_state()?))
    .with_runtime_state(Some(machine.runtime_state()?))
    .with_serial_port_snapshot(Some(machine.serial_port_state()?))
    .with_execution_diagnostic_report(machine.execution_diagnostic_report())
    .with_recent_hle_software_interrupt_state((!recent_hle_software_interrupt_state.is_empty()).then_some(recent_hle_software_interrupt_state))
    .with_cartridge_hardware_snapshot(machine.cartridge_hardware_state()?))
}
