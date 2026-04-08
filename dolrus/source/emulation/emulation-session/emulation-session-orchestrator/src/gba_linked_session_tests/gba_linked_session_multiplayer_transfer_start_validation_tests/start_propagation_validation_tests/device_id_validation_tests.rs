use super::super::super::gba_linked_session_test_support::*;
use super::shared::*;

#[test]
fn step_rejects_duplicate_multiplayer_device_ids_before_start_propagation() {
    let session_id = SessionId(124);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    assert_eq!(session.set_serial_multiplayer_device_id(1, 0).unwrap(), 0);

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
fn step_rejects_second_machine_duplicate_multiplayer_device_ids_before_start_propagation_in_three_machine_sessions() {
    run_duplicate_multiplayer_device_id_before_start_propagation_test(SessionId(256), &[0x1111, 0x2222, 0x3333], 1, 0);
}

#[test]
fn step_rejects_primary_machine_duplicate_multiplayer_device_ids_before_start_propagation_in_three_machine_sessions() {
    run_duplicate_multiplayer_device_id_before_start_propagation_test(SessionId(613), &[0x1111, 0x2222, 0x3333], 0, 1);
}

#[test]
fn step_rejects_second_machine_duplicate_multiplayer_device_ids_before_start_propagation_in_four_machine_sessions() {
    run_duplicate_multiplayer_device_id_before_start_propagation_test(SessionId(257), &[0x1111, 0x2222, 0x3333, 0x4444], 1, 0);
}

#[test]
fn step_rejects_primary_machine_duplicate_multiplayer_device_ids_before_start_propagation_in_four_machine_sessions() {
    run_duplicate_multiplayer_device_id_before_start_propagation_test(SessionId(614), &[0x1111, 0x2222, 0x3333, 0x4444], 0, 1);
}

#[test]
fn step_rejects_third_machine_duplicate_multiplayer_device_ids_before_start_propagation_in_four_machine_sessions() {
    run_duplicate_multiplayer_device_id_before_start_propagation_test(SessionId(616), &[0x1111, 0x2222, 0x3333, 0x4444], 2, 1);
}

#[test]
fn step_rejects_third_machine_duplicate_multiplayer_device_ids_before_start_propagation() {
    run_duplicate_multiplayer_device_id_before_start_propagation_test(SessionId(162), &[0x1111, 0x2222, 0x3333], 2, 1);
}

#[test]
fn step_rejects_fourth_machine_duplicate_multiplayer_device_ids_before_start_propagation() {
    run_duplicate_multiplayer_device_id_before_start_propagation_test(SessionId(169), &[0x1111, 0x2222, 0x3333, 0x4444], 3, 2);
}

#[test]
fn step_rejects_out_of_range_multiplayer_device_ids_before_start_propagation() {
    let session_id = SessionId(125);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    assert_eq!(session.set_serial_multiplayer_device_id(1, 2).unwrap(), 2);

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
fn step_rejects_second_machine_out_of_range_multiplayer_device_ids_before_start_propagation_in_three_machine_sessions() {
    run_out_of_range_multiplayer_device_id_before_start_propagation_test(SessionId(258), &[0x1111, 0x2222, 0x3333], 1, 3);
}

#[test]
fn step_rejects_primary_machine_out_of_range_multiplayer_device_ids_before_start_propagation_in_three_machine_sessions() {
    run_out_of_range_multiplayer_device_id_before_start_propagation_test(SessionId(615), &[0x1111, 0x2222, 0x3333], 0, 3);
}

#[test]
fn step_rejects_third_machine_out_of_range_multiplayer_device_ids_before_start_propagation() {
    run_out_of_range_multiplayer_device_id_before_start_propagation_test(SessionId(163), &[0x1111, 0x2222, 0x3333], 2, 3);
}
