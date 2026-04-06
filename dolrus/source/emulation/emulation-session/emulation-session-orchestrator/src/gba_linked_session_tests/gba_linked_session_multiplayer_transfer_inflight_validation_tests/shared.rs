use super::super::gba_linked_session_test_support::*;

fn build_configured_multiplayer_validation_session(
    session_id: SessionId,
    send_data_values: &[u16],
) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, send_data_values.len()).unwrap();

    for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
        let serial_control_value = if machine_index == 0 { 0x2082 } else { 0x2002 };
        configure_multiplayer_port(&mut session, machine_index, *send_data_value, serial_control_value);
    }

    session
}

pub(super) fn build_multiplayer_zero_cycle_propagated_validation_session(
    session_id: SessionId,
    send_data_values: &[u16],
) -> GbaLinkedSession {
    let mut session = build_configured_multiplayer_validation_session(session_id, send_data_values);

    let propagation_step_outcome = session.step(0).unwrap();
    assert!(
        propagation_step_outcome
            .multiplayer_link_step_outcome()
            .propagated_master_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer()
    );

    session
}

pub(super) fn build_multiplayer_inflight_validation_session(
    session_id: SessionId,
    send_data_values: &[u16],
) -> GbaLinkedSession {
    let mut session = build_configured_multiplayer_validation_session(session_id, send_data_values);
    session.step(1).unwrap();

    session
}

pub(super) fn build_active_multiplayer_start_tracking_validation_session(
    session_id: SessionId,
    send_data_values: &[u16],
) -> GbaLinkedSession {
    let mut session = build_configured_multiplayer_validation_session(session_id, send_data_values);

    for secondary_machine_index in 1..send_data_values.len() {
        session
            .activate_secondary_multiplayer_transfer(secondary_machine_index)
            .unwrap();
    }

    session
}

pub(super) fn build_multiplayer_received_data(send_data_values: &[u16]) -> [u16; 4] {
    let mut received_data = [0xFFFF; 4];
    for (machine_index, send_data_value) in send_data_values.iter().enumerate() {
        received_data[machine_index] = *send_data_value;
    }

    received_data
}
