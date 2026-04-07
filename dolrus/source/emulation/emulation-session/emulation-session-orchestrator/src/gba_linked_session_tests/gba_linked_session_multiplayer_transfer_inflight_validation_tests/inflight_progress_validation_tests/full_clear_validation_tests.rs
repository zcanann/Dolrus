use super::super::super::gba_linked_session_multiplayer_transfer_inflight_validation_tests::shared::*;
use super::super::super::gba_linked_session_test_support::*;
use super::super::{FOUR_MACHINE_SEND_DATA, THREE_MACHINE_SEND_DATA, TWO_MACHINE_SEND_DATA};

#[test]
fn step_rejects_fully_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    run_fully_cleared_multiplayer_transfer_before_owner_completion_validation_test(SessionId(123), &TWO_MACHINE_SEND_DATA);
}

#[test]
fn step_rejects_fully_cleared_three_machine_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    run_fully_cleared_multiplayer_transfer_before_owner_completion_validation_test(SessionId(154), &THREE_MACHINE_SEND_DATA);
}

#[test]
fn step_rejects_fully_cleared_four_machine_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    run_fully_cleared_multiplayer_transfer_before_owner_completion_validation_test(SessionId(160), &FOUR_MACHINE_SEND_DATA);
}

fn run_fully_cleared_multiplayer_transfer_before_owner_completion_validation_test(
    session_id: SessionId,
    send_data_values: &[u16],
) {
    let mut session = build_multiplayer_inflight_validation_session(session_id, send_data_values);

    for machine_index in 0..send_data_values.len() {
        let ready_cycle_count = session
            .machine(machine_index)
            .unwrap()
            .active_serial_transfer()
            .unwrap()
            .unwrap()
            .remaining_cycle_count();
        assert!(
            session
                .advance_serial_transfer_cycles(machine_index, ready_cycle_count)
                .unwrap()
        );
        session
            .finish_serial_transfer(
                machine_index,
                emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                    received_data: build_multiplayer_received_data(send_data_values),
                },
                None,
            )
            .unwrap();
    }

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed an in-flight Multiplayer transfer disappear before the session owner completed it"
    );

    for machine_index in 0..send_data_values.len() {
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap(),
            None
        );
    }
}
