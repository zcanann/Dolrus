use super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_multiplayer_transfers_when_attached_topology_drifted() {
    let session_id = SessionId(32);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    session
        .machine_mut(1)
        .unwrap()
        .set_serial_connected_device_count(0)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected connected device count 1 for 2 attached machines before propagating a multiplayer transfer start, but machine 1 reported 0"
    );
}

#[test]
fn step_rejects_secondary_started_multiplayer_transfers_before_machine_0() {
    let session_id = SessionId(122);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2002);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    session
        .machine_mut(1)
        .unwrap()
        .activate_secondary_multiplayer_transfer()
        .unwrap();
    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a multiplayer transfer start because no active machine 0 transfer was found"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(
        session.machine(1).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 1,
            device_id: 1,
            send_data: 0x2222,
            remaining_cycle_count: expected_cycle_count,
            total_cycle_count: expected_cycle_count,
        })
    );
}

#[test]
fn step_rejects_primary_multiplayer_transfer_start_after_machine_0_advanced_its_countdown() {
    let session_id = SessionId(123);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);

    assert!(
        !session
            .machine_mut(0)
            .unwrap()
            .advance_serial_transfer_cycles(1)
    );

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a multiplayer transfer start after machine 0 has already advanced its countdown"
    );
    assert_eq!(
        active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()),
        active_multiplayer_cycle_count(session.machine(0).unwrap()) - 1
    );
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}
