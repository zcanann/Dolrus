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

#[test]
fn step_rejects_duplicate_multiplayer_device_ids_before_start_propagation() {
    let session_id = SessionId(124);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    assert_eq!(
        session
            .machine_mut(1)
            .unwrap()
            .set_serial_multiplayer_device_id(0)
            .unwrap(),
        0
    );

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed duplicate multiplayer device id 0 while propagating a transfer start"
    );
    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        0
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        0
    );
}

#[test]
fn step_rejects_out_of_range_multiplayer_device_ids_before_start_propagation() {
    let session_id = SessionId(125);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    assert_eq!(
        session
            .machine_mut(1)
            .unwrap()
            .set_serial_multiplayer_device_id(2)
            .unwrap(),
        2
    );

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed multiplayer device id 2 outside the 2 attached machines while propagating a transfer start"
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        2
    );
}

#[test]
fn step_rejects_partially_started_multiplayer_transfers_before_start_propagation() {
    let session_id = SessionId(126);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    configure_multiplayer_port(session.machine_mut(2).unwrap(), 0x3333, 0x2002);
    session
        .machine_mut(1)
        .unwrap()
        .activate_secondary_multiplayer_transfer()
        .unwrap();
    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed 2 active multiplayer transfers across 3 attached machines before start propagation; expected only machine 0 to be active"
    );
    assert_eq!(
        session.machine(1).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 2,
            device_id: 1,
            send_data: 0x2222,
            remaining_cycle_count: expected_cycle_count,
            total_cycle_count: expected_cycle_count,
        })
    );
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_diverged_multiplayer_transfer_cycle_counts_before_start_propagation() {
    let session_id = SessionId(127);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2003);
    configure_multiplayer_port(session.machine_mut(2).unwrap(), 0x3333, 0x2002);

    let master_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let diverged_machine_1_cycle_count = session
        .machine(1)
        .unwrap()
        .serial_port_state()
        .unwrap()
        .configured_transfer_cycle_count()
        .unwrap();

    assert_ne!(diverged_machine_1_cycle_count, master_cycle_count);

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine 1 to expose multiplayer transfer cycle count {master_cycle_count}, but found {diverged_machine_1_cycle_count}"
        )
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .configured_transfer_cycle_count(),
        Some(diverged_machine_1_cycle_count)
    );
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking() {
    let session_id = SessionId(130);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    session
        .machine_mut(1)
        .unwrap()
        .activate_secondary_multiplayer_transfer()
        .unwrap();
    assert_eq!(
        session
            .machine_mut(1)
            .unwrap()
            .set_serial_multiplayer_device_id(0)
            .unwrap(),
        0
    );

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed duplicate multiplayer device id 0 while coordinating already-active multiplayer transfers"
    );
    assert_eq!(
        session.machine(0).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 1,
            device_id: 0,
            send_data: 0x1111,
            remaining_cycle_count: active_multiplayer_cycle_count(session.machine(0).unwrap()),
            total_cycle_count: active_multiplayer_cycle_count(session.machine(0).unwrap()),
        })
    );
    assert_eq!(
        session.machine(1).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 1,
            device_id: 0,
            send_data: 0x2222,
            remaining_cycle_count: active_multiplayer_cycle_count(session.machine(1).unwrap()),
            total_cycle_count: active_multiplayer_cycle_count(session.machine(1).unwrap()),
        })
    );
}

#[test]
fn step_rejects_multiplayer_connected_count_drift_when_all_transfers_are_already_active_before_tracking() {
    let session_id = SessionId(131);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    session
        .machine_mut(1)
        .unwrap()
        .activate_secondary_multiplayer_transfer()
        .unwrap();
    session
        .machine_mut(1)
        .unwrap()
        .set_serial_connected_device_count(0)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected connected device count 1 for 2 attached machines while coordinating already-active multiplayer transfers, but machine 1 reported 0"
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .connected_device_count(),
        0
    );
}

#[test]
fn step_rejects_prepared_multiplayer_transfers_cleared_by_guest_execution_before_coordination() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-mode-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(133);
            let bios_bytes = build_serial_mode_control_write_test_bios(0xC000);
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes),
                    GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes),
                ],
            )
            .unwrap();

            configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
            configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 0 switch serial mode from Multiplayer to JoyBus after multiplayer coordination was prepared but before the session owner advanced it"
            );
            assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_guest_started_secondary_multiplayer_transfers_before_session_propagation() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-secondary-start-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(134);
            let bios_bytes = build_serial_control_write_test_bios(0x2082);
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes),
                    GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes),
                ],
            )
            .unwrap();

            configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
            configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);

            let step_error = session.step(64).unwrap_err();
            let expected_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 1 locally start a Multiplayer transfer before the session owner propagated it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Multiplayer {
                    connected_device_count: 1,
                    device_id: 0,
                    send_data: 0x1111,
                    remaining_cycle_count: expected_cycle_count,
                    total_cycle_count: expected_cycle_count,
                })
            );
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
        })
        .unwrap()
        .join()
        .unwrap();
}
