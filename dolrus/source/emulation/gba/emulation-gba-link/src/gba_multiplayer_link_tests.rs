use emulation_gba_machine::GbaMachine;
use emulation_gba_serial::GbaSerialTransferRequest;

use crate::GbaMultiplayerLink;

#[test]
fn synchronizes_multiplayer_topology_across_attached_machines() {
    let link = GbaMultiplayerLink::new();
    let mut machine_0 = GbaMachine::new().unwrap();
    let mut machine_1 = GbaMachine::new().unwrap();
    let mut machine_2 = GbaMachine::new().unwrap();

    link.synchronize_attached_machines(&mut [&mut machine_0, &mut machine_1, &mut machine_2])
        .unwrap();

    let state_0 = machine_0.serial_port_state().unwrap();
    let state_1 = machine_1.serial_port_state().unwrap();
    let state_2 = machine_2.serial_port_state().unwrap();

    assert_eq!(state_0.multiplayer_device_id(), 0);
    assert_eq!(state_0.connected_device_count(), 2);
    assert_eq!(state_1.multiplayer_device_id(), 1);
    assert_eq!(state_1.connected_device_count(), 2);
    assert_eq!(state_2.multiplayer_device_id(), 2);
    assert_eq!(state_2.connected_device_count(), 2);
}

#[test]
fn waits_until_every_attached_machine_is_ready_before_completing_a_transfer() {
    let link = GbaMultiplayerLink::new();
    let mut machine_0 = GbaMachine::new().unwrap();
    let mut machine_1 = GbaMachine::new().unwrap();

    link.synchronize_attached_machines(&mut [&mut machine_0, &mut machine_1])
        .unwrap();
    configure_multiplayer_port(&mut machine_0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut machine_1, 0x2222, 0x2002);
    assert!(
        link.propagate_master_transfer_start(&mut [&mut machine_0, &mut machine_1])
            .unwrap()
    );

    let total_cycle_count = active_multiplayer_cycle_count(&machine_0);
    assert!(machine_0.advance_serial_transfer_cycles(total_cycle_count));
    assert!(!machine_1.advance_serial_transfer_cycles(total_cycle_count - 1));

    assert!(
        !link
            .complete_ready_transfer(&mut [&mut machine_0, &mut machine_1])
            .unwrap()
    );
    assert!(
        machine_0
            .serial_port_state()
            .unwrap()
            .transfer_ready_to_finish()
    );
    assert!(machine_1.serial_port_state().unwrap().transfer_in_progress());
    assert_eq!(
        machine_0.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 1,
            device_id: 0,
            send_data: 0x1111,
            remaining_cycle_count: 0,
            total_cycle_count,
        })
    );
}

#[test]
fn step_transfer_cycles_propagates_master_start_and_advances_all_attached_machines() {
    let link = GbaMultiplayerLink::new();
    let mut machine_0 = GbaMachine::new().unwrap();
    let mut machine_1 = GbaMachine::new().unwrap();
    let mut machine_2 = GbaMachine::new().unwrap();

    link.synchronize_attached_machines(&mut [&mut machine_0, &mut machine_1, &mut machine_2])
        .unwrap();
    configure_multiplayer_port(&mut machine_0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut machine_1, 0x2222, 0x2002);
    configure_multiplayer_port(&mut machine_2, 0x3333, 0x2002);

    let total_cycle_count = active_multiplayer_cycle_count(&machine_0);
    let step_outcome = link
        .step_transfer_cycles(&mut [&mut machine_0, &mut machine_1, &mut machine_2], 1)
        .unwrap();

    assert!(step_outcome.propagated_master_transfer_start());
    assert!(!step_outcome.completed_transfer());
    assert_eq!(active_multiplayer_remaining_cycle_count(&machine_0), total_cycle_count - 1);
    assert_eq!(active_multiplayer_remaining_cycle_count(&machine_1), total_cycle_count - 1);
    assert_eq!(active_multiplayer_remaining_cycle_count(&machine_2), total_cycle_count - 1);
}

#[test]
fn step_transfer_cycles_completes_ready_multiplayer_transfers_across_attached_machines() {
    let link = GbaMultiplayerLink::new();
    let mut machine_0 = GbaMachine::new().unwrap();
    let mut machine_1 = GbaMachine::new().unwrap();
    let mut machine_2 = GbaMachine::new().unwrap();

    link.synchronize_attached_machines(&mut [&mut machine_0, &mut machine_1, &mut machine_2])
        .unwrap();
    configure_multiplayer_port(&mut machine_0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut machine_1, 0x2222, 0x2002);
    configure_multiplayer_port(&mut machine_2, 0x3333, 0x2002);

    let total_cycle_count = active_multiplayer_cycle_count(&machine_0);
    let in_progress_step = link
        .step_transfer_cycles(&mut [&mut machine_0, &mut machine_1, &mut machine_2], total_cycle_count - 1)
        .unwrap();

    assert!(in_progress_step.propagated_master_transfer_start());
    assert!(!in_progress_step.completed_transfer());
    assert_eq!(active_multiplayer_remaining_cycle_count(&machine_0), 1);
    assert_eq!(active_multiplayer_remaining_cycle_count(&machine_1), 1);
    assert_eq!(active_multiplayer_remaining_cycle_count(&machine_2), 1);

    let completed_step = link
        .step_transfer_cycles(&mut [&mut machine_0, &mut machine_1, &mut machine_2], 1)
        .unwrap();

    assert!(!completed_step.propagated_master_transfer_start());
    assert!(completed_step.completed_transfer());

    let state_0 = machine_0.serial_port_state().unwrap();
    let state_1 = machine_1.serial_port_state().unwrap();
    let state_2 = machine_2.serial_port_state().unwrap();

    assert_eq!(state_0.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(state_1.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(state_2.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(machine_0.active_serial_transfer().unwrap(), None);
    assert_eq!(machine_1.active_serial_transfer().unwrap(), None);
    assert_eq!(machine_2.active_serial_transfer().unwrap(), None);
}

#[test]
fn propagates_master_started_multiplayer_transfers_to_secondary_machines() {
    let link = GbaMultiplayerLink::new();
    let mut machine_0 = GbaMachine::new().unwrap();
    let mut machine_1 = GbaMachine::new().unwrap();
    let mut machine_2 = GbaMachine::new().unwrap();

    link.synchronize_attached_machines(&mut [&mut machine_0, &mut machine_1, &mut machine_2])
        .unwrap();
    configure_multiplayer_port(&mut machine_0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut machine_1, 0x2222, 0x2002);
    configure_multiplayer_port(&mut machine_2, 0x3333, 0x2002);

    assert!(
        link.propagate_master_transfer_start(&mut [&mut machine_0, &mut machine_1, &mut machine_2])
            .unwrap()
    );

    assert_eq!(
        machine_0.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 0,
            send_data: 0x1111,
            remaining_cycle_count: 16_241,
            total_cycle_count: 16_241,
        })
    );
    assert_eq!(
        machine_1.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 1,
            send_data: 0x2222,
            remaining_cycle_count: 16_241,
            total_cycle_count: 16_241,
        })
    );
    assert_eq!(
        machine_2.active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 2,
            send_data: 0x3333,
            remaining_cycle_count: 16_241,
            total_cycle_count: 16_241,
        })
    );
}

#[test]
fn rejects_master_start_propagation_after_transfer_progress_has_advanced() {
    let link = GbaMultiplayerLink::new();
    let mut machine_0 = GbaMachine::new().unwrap();
    let mut machine_1 = GbaMachine::new().unwrap();

    link.synchronize_attached_machines(&mut [&mut machine_0, &mut machine_1])
        .unwrap();
    configure_multiplayer_port(&mut machine_0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut machine_1, 0x2222, 0x2002);

    assert!(!machine_0.advance_serial_transfer_cycles(1));

    let start_propagation_error = link
        .propagate_master_transfer_start(&mut [&mut machine_0, &mut machine_1])
        .unwrap_err();

    assert_eq!(
        start_propagation_error.message(),
        "gba multiplayer link cannot propagate transfer start after the master transfer countdown has advanced"
    );
}

#[test]
fn rejects_multiplayer_transfers_with_unsynchronized_topology() {
    let link = GbaMultiplayerLink::new();
    let mut machine_0 = GbaMachine::new().unwrap();
    let mut machine_1 = GbaMachine::new().unwrap();

    configure_multiplayer_port(&mut machine_0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut machine_1, 0x2222, 0x2002);

    let topology_error = link
        .propagate_master_transfer_start(&mut [&mut machine_0, &mut machine_1])
        .unwrap_err();

    assert_eq!(
        topology_error.message(),
        "gba multiplayer link transfer expects connected device count 1 for 2 attached machines, but machine reported 0"
    );
}

fn configure_multiplayer_port(
    machine: &mut GbaMachine,
    send_data: u16,
    serial_control_value: u16,
) {
    machine.write_serial_mode_control(0x0000).unwrap();
    machine.write_serial_multiplayer_send_data(send_data).unwrap();
    machine.write_serial_control(serial_control_value).unwrap();
}

fn active_multiplayer_cycle_count(machine: &GbaMachine) -> u32 {
    match machine.active_serial_transfer().unwrap().unwrap() {
        GbaSerialTransferRequest::Multiplayer { total_cycle_count, .. } => total_cycle_count,
        GbaSerialTransferRequest::Normal8 { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
            panic!("expected an active multiplayer transfer")
        }
    }
}

fn active_multiplayer_remaining_cycle_count(machine: &GbaMachine) -> u32 {
    match machine.active_serial_transfer().unwrap().unwrap() {
        GbaSerialTransferRequest::Multiplayer { remaining_cycle_count, .. } => remaining_cycle_count,
        GbaSerialTransferRequest::Normal8 { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
            panic!("expected an active multiplayer transfer")
        }
    }
}
