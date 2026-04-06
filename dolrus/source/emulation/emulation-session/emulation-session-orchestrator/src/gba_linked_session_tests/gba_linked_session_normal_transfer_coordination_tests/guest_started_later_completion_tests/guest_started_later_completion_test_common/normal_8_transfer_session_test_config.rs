use super::super::super::super::gba_linked_session_test_support::*;
use super::guest_started_later_completion_session_test_support::GuestStartedNormalTransferSessionTestConfig;

pub(crate) fn normal_8_guest_started_transfer_session_test_config() -> GuestStartedNormalTransferSessionTestConfig<u8> {
    GuestStartedNormalTransferSessionTestConfig {
        configured_serial_control_value: 0x4000,
        guest_start_control_value: 0x4082,
        transfer_mode: GbaSerialMode::Normal8,
        idle_received_value: 0xFF,
        configure_port: configure_normal_8_port,
        read_received_value: read_normal_8_data,
        write_send_data: write_normal_8_data,
        complete_transfer: complete_normal_8_transfer,
        cycle_count_mutation_control_value: normal_8_cycle_count_mutation_control_value,
    }
}

fn read_normal_8_data(machine: &GbaMachine) -> u8 {
    machine.serial_port_state().unwrap().normal_8_data()
}

fn write_normal_8_data(
    session: &mut GbaLinkedSession,
    machine_index: usize,
    send_data: u8,
) {
    session
        .write_serial_normal_8_data(machine_index, send_data)
        .unwrap();
}

fn complete_normal_8_transfer(received_value: u8) -> emulation_gba_serial::GbaSerialTransferCompletion {
    emulation_gba_serial::GbaSerialTransferCompletion::Normal8 { received_value }
}

fn normal_8_cycle_count_mutation_control_value(machine_index: usize) -> u16 {
    if machine_index == 0 { 0x4080 } else { 0x4082 }
}
