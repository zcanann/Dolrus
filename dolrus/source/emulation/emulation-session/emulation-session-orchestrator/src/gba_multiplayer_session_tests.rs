use emulation_gba_serial::{GbaSerialMode, GbaSerialTransferRequest};
use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId};

use crate::GbaMultiplayerSession;

#[test]
fn new_session_tracks_gba_handles_and_synchronizes_multiplayer_topology() {
    let session_id = SessionId(23);
    let session = GbaMultiplayerSession::new(session_id, 3).unwrap();
    let topology_summary = session.topology_summary();

    assert_eq!(topology_summary.session_id(), session_id);
    assert_eq!(topology_summary.console_handles().len(), 3);
    assert_eq!(
        topology_summary.console_handles()[0],
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        topology_summary.console_handles()[1],
        ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(topology_summary.console_count_by_kind(ConsoleKind::GameBoyAdvance), 3);

    let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();

    assert_eq!(machine_0_state.mode(), GbaSerialMode::Gpio);
    assert_eq!(machine_0_state.multiplayer_device_id(), 0);
    assert_eq!(machine_0_state.connected_device_count(), 2);
    assert_eq!(machine_1_state.multiplayer_device_id(), 1);
    assert_eq!(machine_1_state.connected_device_count(), 2);
    assert_eq!(machine_2_state.multiplayer_device_id(), 2);
    assert_eq!(machine_2_state.connected_device_count(), 2);
}

#[test]
fn step_coordinates_multiplayer_transfers_across_attached_machines() {
    let session_id = SessionId(24);
    let mut session = GbaMultiplayerSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    configure_multiplayer_port(session.machine_mut(2).unwrap(), 0x3333, 0x2002);

    let total_cycle_count = match session
        .machine(0)
        .unwrap()
        .active_serial_transfer()
        .unwrap()
        .unwrap()
    {
        GbaSerialTransferRequest::Multiplayer { total_cycle_count, .. } => total_cycle_count,
        GbaSerialTransferRequest::Normal8 { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
            panic!("expected an active multiplayer transfer")
        }
    };
    let step_outcome = session.step(total_cycle_count).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 3);
    assert!(
        step_outcome
            .link_step_outcome()
            .propagated_master_transfer_start()
    );
    assert!(step_outcome.link_step_outcome().completed_transfer());
    assert!(
        !step_outcome
            .machine_step_outcome(0)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );
    assert!(
        !step_outcome
            .machine_step_outcome(1)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );
    assert!(
        !step_outcome
            .machine_step_outcome(2)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );

    let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();

    assert_eq!(machine_0_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(machine_1_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(machine_2_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_non_multiplayer_serial_transfers_before_machine_state_advances() {
    let session_id = SessionId(25);
    let mut session = GbaMultiplayerSession::new(session_id, 2).unwrap();

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_mode_control(0x0000)
        .unwrap();
    assert_eq!(
        session
            .machine_mut(0)
            .unwrap()
            .write_serial_normal_32_data(0x5566_7788)
            .unwrap(),
        0x5566_7788
    );
    assert_eq!(
        session
            .machine_mut(0)
            .unwrap()
            .write_serial_control(0x5082)
            .unwrap(),
        0x5086
    );

    let step_error = session.step(128).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba multiplayer session cannot step an active linked transfer because machine 0 is configured for Normal32; only multiplayer serial mode is supported here"
    );
    assert_eq!(
        session.machine(0).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal32 {
            send_data: 0x5566_7788,
            remaining_cycle_count: 256,
            total_cycle_count: 256,
        })
    );
}

fn configure_multiplayer_port(
    machine: &mut emulation_gba_machine::GbaMachine,
    send_data: u16,
    serial_control_value: u16,
) {
    machine.write_serial_mode_control(0x0000).unwrap();
    machine.write_serial_multiplayer_send_data(send_data).unwrap();
    machine.write_serial_control(serial_control_value).unwrap();
}
