use super::super::super::super::gba_linked_session_test_support::*;
use super::guest_started_later_completion_session_test_support::GuestStartedNormalTransferSessionTestConfig;

pub(crate) fn normal_32_guest_started_transfer_session_test_config() -> GuestStartedNormalTransferSessionTestConfig<u32> {
    GuestStartedNormalTransferSessionTestConfig {
        configured_serial_control_value: 0x5000,
        guest_start_control_value: 0x5082,
        transfer_mode: GbaSerialMode::Normal32,
        idle_received_value: 0xFFFF_FFFF,
        configure_port: configure_normal_32_port,
        read_received_value: read_normal_32_data,
        write_send_data: write_normal_32_data,
        complete_transfer: complete_normal_32_transfer,
        cycle_count_mutation_control_value: normal_32_cycle_count_mutation_control_value,
    }
}

fn read_normal_32_data(machine: &GbaMachine) -> u32 {
    machine.serial_port_state().unwrap().normal_32_data()
}

fn write_normal_32_data(
    session: &mut GbaLinkedSession,
    machine_index: usize,
    send_data: u32,
) {
    session
        .write_serial_normal_32_data(machine_index, send_data)
        .unwrap();
}

fn complete_normal_32_transfer(received_value: u32) -> emulation_gba_serial::GbaSerialTransferCompletion {
    emulation_gba_serial::GbaSerialTransferCompletion::Normal32 { received_value }
}

fn normal_32_cycle_count_mutation_control_value(machine_index: usize) -> u16 {
    if machine_index == 0 { 0x5080 } else { 0x5082 }
}
