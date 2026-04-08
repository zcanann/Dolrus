use super::super::super::gba_linked_session_test_support::*;
use super::shared::*;

#[test]
fn step_rejects_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking() {
    let session_id = SessionId(130);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.activate_secondary_multiplayer_transfer(1).unwrap();
    assert_eq!(session.set_serial_multiplayer_device_id(1, 0).unwrap(), 0);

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
fn step_rejects_primary_machine_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking() {
    run_multiplayer_duplicate_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(572), &[0x1111, 0x2222], 0, 1);
}

#[test]
fn step_rejects_second_machine_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking_in_three_machine_sessions() {
    run_multiplayer_duplicate_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(247), &[0x1111, 0x2222, 0x3333], 1, 0);
}

#[test]
fn step_rejects_primary_machine_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking_in_three_machine_sessions() {
    run_multiplayer_duplicate_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(573), &[0x1111, 0x2222, 0x3333], 0, 1);
}

#[test]
fn step_rejects_second_machine_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking_in_four_machine_sessions() {
    run_multiplayer_duplicate_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(248), &[0x1111, 0x2222, 0x3333, 0x4444], 1, 0);
}

#[test]
fn step_rejects_primary_machine_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking_in_four_machine_sessions() {
    run_multiplayer_duplicate_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(574), &[0x1111, 0x2222, 0x3333, 0x4444], 0, 1);
}

#[test]
fn step_rejects_third_machine_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking() {
    run_multiplayer_duplicate_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(165), &[0x1111, 0x2222, 0x3333], 2, 1);
}

#[test]
fn step_rejects_fourth_machine_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking() {
    run_multiplayer_duplicate_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(229), &[0x1111, 0x2222, 0x3333, 0x4444], 3, 2);
}

#[test]
fn step_rejects_third_machine_duplicate_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking_in_four_machine_sessions() {
    run_multiplayer_duplicate_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(259), &[0x1111, 0x2222, 0x3333, 0x4444], 2, 1);
}

#[test]
fn step_rejects_out_of_range_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking() {
    let session_id = SessionId(167);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.activate_secondary_multiplayer_transfer(1).unwrap();
    assert_eq!(session.set_serial_multiplayer_device_id(1, 2).unwrap(), 2);

    let step_error = session.step(0).unwrap_err();
    let expected_cycle_count = active_multiplayer_cycle_count(session.machine(1).unwrap());

    assert_eq!(
        step_error.message(),
        "gba linked session observed multiplayer device id 2 outside the 2 attached machines while coordinating already-active multiplayer transfers"
    );
    assert_eq!(
        session.machine(1).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Multiplayer {
            connected_device_count: 1,
            device_id: 2,
            send_data: 0x2222,
            remaining_cycle_count: expected_cycle_count,
            total_cycle_count: expected_cycle_count,
        })
    );
}

#[test]
fn step_rejects_primary_machine_out_of_range_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking() {
    run_multiplayer_out_of_range_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(575), &[0x1111, 0x2222], 0, 2);
}

#[test]
fn step_rejects_second_machine_out_of_range_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking_in_three_machine_sessions() {
    run_multiplayer_out_of_range_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(249), &[0x1111, 0x2222, 0x3333], 1, 3);
}

#[test]
fn step_rejects_primary_machine_out_of_range_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking_in_three_machine_sessions() {
    run_multiplayer_out_of_range_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(576), &[0x1111, 0x2222, 0x3333], 0, 3);
}

#[test]
fn step_rejects_third_machine_out_of_range_multiplayer_device_ids_when_all_transfers_are_already_active_before_tracking() {
    run_multiplayer_out_of_range_device_id_when_all_transfers_are_already_active_before_tracking_test(SessionId(168), &[0x1111, 0x2222, 0x3333], 2, 3);
}
