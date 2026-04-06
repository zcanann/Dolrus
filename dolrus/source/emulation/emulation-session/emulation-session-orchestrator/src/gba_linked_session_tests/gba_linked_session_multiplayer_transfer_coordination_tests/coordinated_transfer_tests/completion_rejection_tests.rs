use super::super::super::gba_linked_session_test_support::*;

#[test]
fn completion_rejects_primary_machine_duplicate_multiplayer_device_id_when_ready_transfers_are_completed() {
    let mut session = build_two_machine_ready_multiplayer_completion_session(SessionId(325));

    assert_eq!(session.set_serial_multiplayer_device_id(0, 1).unwrap(), 1);

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session observed duplicate multiplayer device id 1 while completing a multiplayer transfer"
    );
    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        1
    );
    assert_ready_multiplayer_transfers_remain_active(&session, 2);
}

#[test]
fn completion_rejects_second_machine_duplicate_multiplayer_device_id_when_ready_transfers_are_completed() {
    let mut session = build_two_machine_ready_multiplayer_completion_session(SessionId(326));

    assert_eq!(session.set_serial_multiplayer_device_id(1, 0).unwrap(), 0);

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session observed duplicate multiplayer device id 0 while completing a multiplayer transfer"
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
    assert_ready_multiplayer_transfers_remain_active(&session, 2);
}

#[test]
fn completion_rejects_primary_machine_out_of_range_multiplayer_device_id_when_ready_transfers_are_completed() {
    let mut session = build_two_machine_ready_multiplayer_completion_session(SessionId(327));

    assert_eq!(session.set_serial_multiplayer_device_id(0, 2).unwrap(), 2);

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session observed multiplayer device id 2 outside the 2 attached machines while completing a multiplayer transfer"
    );
    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        2
    );
    assert_ready_multiplayer_transfers_remain_active(&session, 2);
}

#[test]
fn completion_rejects_second_machine_out_of_range_multiplayer_device_id_when_ready_transfers_are_completed() {
    let mut session = build_two_machine_ready_multiplayer_completion_session(SessionId(328));

    assert_eq!(session.set_serial_multiplayer_device_id(1, 2).unwrap(), 2);

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session observed multiplayer device id 2 outside the 2 attached machines while completing a multiplayer transfer"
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
    assert_ready_multiplayer_transfers_remain_active(&session, 2);
}

#[test]
fn completion_rejects_primary_machine_multiplayer_connected_count_drift_when_ready_transfers_are_completed() {
    let mut session = build_two_machine_ready_multiplayer_completion_session(SessionId(329));

    session.set_serial_connected_device_count(0, 0).unwrap();

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session expected connected device count 1 for 2 attached machines while completing a multiplayer transfer, but machine 0 reported 0"
    );
    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .connected_device_count(),
        0
    );
    assert_ready_multiplayer_transfers_remain_active(&session, 2);
}

#[test]
fn completion_rejects_second_machine_multiplayer_connected_count_drift_when_ready_transfers_are_completed() {
    let mut session = build_two_machine_ready_multiplayer_completion_session(SessionId(330));

    session.set_serial_connected_device_count(1, 0).unwrap();

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        "gba linked session expected connected device count 1 for 2 attached machines while completing a multiplayer transfer, but machine 1 reported 0"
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
    assert_ready_multiplayer_transfers_remain_active(&session, 2);
}

#[test]
fn completion_rejects_duplicate_multiplayer_device_ids_when_ready_transfers_are_completed() {
    run_multiplayer_duplicate_device_id_completion_rejection_test(SessionId(231), 3, 2, 1);
}

#[test]
fn completion_rejects_second_machine_duplicate_multiplayer_device_id_when_three_machine_ready_transfers_are_completed() {
    run_multiplayer_duplicate_device_id_completion_rejection_test(SessionId(404), 3, 1, 0);
}

#[test]
fn completion_rejects_second_machine_duplicate_multiplayer_device_id_when_four_machine_ready_transfers_are_completed() {
    run_multiplayer_duplicate_device_id_completion_rejection_test(SessionId(405), 4, 1, 0);
}

#[test]
fn completion_rejects_out_of_range_multiplayer_device_ids_when_ready_transfers_are_completed() {
    run_multiplayer_out_of_range_device_id_completion_rejection_test(SessionId(232), 3, 2);
}

#[test]
fn completion_rejects_second_machine_out_of_range_multiplayer_device_id_when_three_machine_ready_transfers_are_completed() {
    run_multiplayer_out_of_range_device_id_completion_rejection_test(SessionId(406), 3, 1);
}

#[test]
fn completion_rejects_multiplayer_connected_count_drift_when_ready_transfers_are_completed() {
    run_multiplayer_connected_count_drift_completion_rejection_test(SessionId(233), 3, 2, 1);
}

#[test]
fn completion_rejects_second_machine_multiplayer_connected_count_drift_when_three_machine_ready_transfers_are_completed() {
    run_multiplayer_connected_count_drift_completion_rejection_test(SessionId(407), 3, 1, 1);
}

#[test]
fn completion_rejects_fourth_machine_duplicate_multiplayer_device_id_when_ready_transfers_are_completed() {
    run_multiplayer_duplicate_device_id_completion_rejection_test(SessionId(331), 4, 3, 2);
}

#[test]
fn completion_rejects_fourth_machine_multiplayer_connected_count_drift_when_ready_transfers_are_completed() {
    run_multiplayer_connected_count_drift_completion_rejection_test(SessionId(332), 4, 3, 2);
}

#[test]
fn completion_rejects_second_machine_multiplayer_connected_count_drift_when_four_machine_ready_transfers_are_completed() {
    run_multiplayer_connected_count_drift_completion_rejection_test(SessionId(408), 4, 1, 2);
}

fn run_multiplayer_duplicate_device_id_completion_rejection_test(
    session_id: SessionId,
    machine_count: usize,
    mutated_machine_index: usize,
    duplicated_device_id: u8,
) {
    let mut session = build_ready_multiplayer_completion_session(session_id, machine_count);

    assert_eq!(
        session
            .set_serial_multiplayer_device_id(mutated_machine_index, duplicated_device_id)
            .unwrap(),
        duplicated_device_id
    );

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        format!("gba linked session observed duplicate multiplayer device id {duplicated_device_id} while completing a multiplayer transfer")
    );
    assert_eq!(
        session
            .machine(mutated_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        duplicated_device_id
    );
    assert_ready_multiplayer_transfers_remain_active(&session, machine_count);
}

fn run_multiplayer_out_of_range_device_id_completion_rejection_test(
    session_id: SessionId,
    machine_count: usize,
    mutated_machine_index: usize,
) {
    let mut session = build_ready_multiplayer_completion_session(session_id, machine_count);
    let out_of_range_device_id = machine_count as u8;

    assert_eq!(
        session
            .set_serial_multiplayer_device_id(mutated_machine_index, out_of_range_device_id)
            .unwrap(),
        out_of_range_device_id
    );

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        format!(
            "gba linked session observed multiplayer device id {out_of_range_device_id} outside the {machine_count} attached machines while completing a multiplayer transfer"
        )
    );
    assert_eq!(
        session
            .machine(mutated_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .multiplayer_device_id(),
        out_of_range_device_id
    );
    assert_ready_multiplayer_transfers_remain_active(&session, machine_count);
}

fn run_multiplayer_connected_count_drift_completion_rejection_test(
    session_id: SessionId,
    machine_count: usize,
    mutated_machine_index: usize,
    drifted_connected_device_count: u8,
) {
    let mut session = build_ready_multiplayer_completion_session(session_id, machine_count);
    let expected_connected_device_count = machine_count as u8 - 1;

    session
        .set_serial_connected_device_count(mutated_machine_index, drifted_connected_device_count)
        .unwrap();

    let completion_error = session
        .complete_ready_multiplayer_transfer_for_test(0)
        .unwrap_err();

    assert_eq!(
        completion_error.message(),
        format!(
            "gba linked session expected connected device count {expected_connected_device_count} for {machine_count} attached machines while completing a multiplayer transfer, but machine {mutated_machine_index} reported {drifted_connected_device_count}"
        )
    );
    assert_eq!(
        session
            .machine(mutated_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .connected_device_count(),
        drifted_connected_device_count
    );
    assert_ready_multiplayer_transfers_remain_active(&session, machine_count);
}

fn build_two_machine_ready_multiplayer_completion_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.activate_secondary_multiplayer_transfer(1).unwrap();

    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    for machine_index in 0..2 {
        assert!(
            session
                .advance_serial_transfer_cycles(machine_index, total_cycle_count)
                .unwrap()
        );
    }

    session
}

fn build_three_machine_ready_multiplayer_completion_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_three_machine_active_multiplayer_start_session(session_id);
    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

    for machine_index in 0..3 {
        assert!(
            session
                .advance_serial_transfer_cycles(machine_index, total_cycle_count)
                .unwrap()
        );
    }

    session
}

pub(super) fn build_four_machine_ready_multiplayer_completion_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_four_machine_active_multiplayer_start_session(session_id);
    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());

    for machine_index in 0..4 {
        assert!(
            session
                .advance_serial_transfer_cycles(machine_index, total_cycle_count)
                .unwrap()
        );
    }

    session
}

fn build_ready_multiplayer_completion_session(
    session_id: SessionId,
    machine_count: usize,
) -> GbaLinkedSession {
    match machine_count {
        2 => build_two_machine_ready_multiplayer_completion_session(session_id),
        3 => build_three_machine_ready_multiplayer_completion_session(session_id),
        4 => build_four_machine_ready_multiplayer_completion_session(session_id),
        _ => panic!("unsupported ready multiplayer completion machine count: {machine_count}"),
    }
}

fn assert_ready_multiplayer_transfers_remain_active(
    session: &GbaLinkedSession,
    machine_count: usize,
) {
    for machine_index in 0..machine_count {
        assert!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap()
                .is_some()
        );
    }
}
