use super::{GbaLinkedSession, GbaLinkedSessionStepTestSupport, GbaMachine, GbaSerialMode, GbaSerialTransferRequest, SessionId};

pub(crate) fn configure_multiplayer_port(
    session: &mut GbaLinkedSession,
    console_index: usize,
    send_data: u16,
    serial_control_value: u16,
) {
    session
        .write_serial_mode_control(console_index, 0x0000)
        .unwrap();
    session
        .write_serial_multiplayer_send_data(console_index, send_data)
        .unwrap();
    session
        .write_serial_control(console_index, serial_control_value)
        .unwrap();
}

pub(crate) fn configure_normal_8_port(
    session: &mut GbaLinkedSession,
    console_index: usize,
    send_data: u8,
    serial_control_value: u16,
) {
    session
        .write_serial_mode_control(console_index, 0x0000)
        .unwrap();
    session
        .write_serial_normal_8_data(console_index, send_data)
        .unwrap();
    session
        .write_serial_control(console_index, serial_control_value)
        .unwrap();
}

pub(crate) fn configure_normal_32_port(
    session: &mut GbaLinkedSession,
    console_index: usize,
    send_data: u32,
    serial_control_value: u16,
) {
    session
        .write_serial_mode_control(console_index, 0x0000)
        .unwrap();
    session
        .write_serial_normal_32_data(console_index, send_data)
        .unwrap();
    session
        .write_serial_control(console_index, serial_control_value)
        .unwrap();
}

pub(crate) fn configure_pending_game_boy_player_joybus_transfer(
    session: &mut GbaLinkedSession,
    console_index: usize,
    joybus_transmit_data: u32,
) {
    session
        .write_serial_mode_control(console_index, 0xC000)
        .unwrap();
    session
        .write_serial_joybus_transmit_data(console_index, joybus_transmit_data)
        .unwrap();
}

pub(crate) fn build_three_machine_prepared_multiplayer_start_session(session_id: SessionId) -> GbaLinkedSession {
    build_prepared_multiplayer_start_session(session_id, &[(0x1111, 0x2082), (0x2222, 0x2002), (0x3333, 0x2002)])
}

pub(crate) fn build_three_machine_active_multiplayer_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_three_machine_prepared_multiplayer_start_session(session_id);

    session.activate_secondary_multiplayer_transfer(1).unwrap();
    session.activate_secondary_multiplayer_transfer(2).unwrap();

    session
}

pub(crate) fn build_four_machine_prepared_multiplayer_start_session(session_id: SessionId) -> GbaLinkedSession {
    build_prepared_multiplayer_start_session(
        session_id,
        &[
            (0x1111, 0x2082),
            (0x2222, 0x2002),
            (0x3333, 0x2002),
            (0x4444, 0x2002),
        ],
    )
}

pub(crate) fn build_four_machine_active_multiplayer_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_four_machine_prepared_multiplayer_start_session(session_id);

    session.activate_secondary_multiplayer_transfer(1).unwrap();
    session.activate_secondary_multiplayer_transfer(2).unwrap();
    session.activate_secondary_multiplayer_transfer(3).unwrap();

    session
}

pub(crate) fn build_two_machine_ready_multiplayer_completion_session(session_id: SessionId) -> GbaLinkedSession {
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

pub(crate) fn build_three_machine_ready_multiplayer_completion_session(session_id: SessionId) -> GbaLinkedSession {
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

pub(crate) fn build_four_machine_ready_multiplayer_completion_session(session_id: SessionId) -> GbaLinkedSession {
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

pub(crate) fn build_three_machine_prepared_normal_8_start_session(session_id: SessionId) -> GbaLinkedSession {
    build_prepared_normal_8_start_session(session_id, &[(0x11, 0x4082), (0x22, 0x4000), (0x33, 0x4000)])
}

pub(crate) fn build_three_machine_active_normal_8_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_three_machine_prepared_normal_8_start_session(session_id);

    session.activate_secondary_normal_transfer(1, 64).unwrap();
    session.activate_secondary_normal_transfer(2, 64).unwrap();

    session
}

pub(crate) fn build_four_machine_prepared_normal_8_start_session(session_id: SessionId) -> GbaLinkedSession {
    build_prepared_normal_8_start_session(session_id, &[(0x11, 0x4082), (0x22, 0x4000), (0x33, 0x4000), (0x44, 0x4000)])
}

pub(crate) fn build_four_machine_active_normal_8_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_four_machine_prepared_normal_8_start_session(session_id);

    session.activate_secondary_normal_transfer(1, 64).unwrap();
    session.activate_secondary_normal_transfer(2, 64).unwrap();
    session.activate_secondary_normal_transfer(3, 64).unwrap();

    session
}

pub(crate) fn build_three_machine_prepared_normal_32_start_session(session_id: SessionId) -> GbaLinkedSession {
    build_prepared_normal_32_start_session(
        session_id,
        &[
            (0x1122_3344, 0x5082),
            (0x5566_7788, 0x5000),
            (0x99AA_BBCC, 0x5000),
        ],
    )
}

pub(crate) fn build_three_machine_active_normal_32_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_three_machine_prepared_normal_32_start_session(session_id);

    session.activate_secondary_normal_transfer(1, 256).unwrap();
    session.activate_secondary_normal_transfer(2, 256).unwrap();

    session
}

pub(crate) fn build_four_machine_prepared_normal_32_start_session(session_id: SessionId) -> GbaLinkedSession {
    build_prepared_normal_32_start_session(
        session_id,
        &[
            (0x1122_3344, 0x5082),
            (0x5566_7788, 0x5000),
            (0x99AA_BBCC, 0x5000),
            (0xDDEE_FF00, 0x5000),
        ],
    )
}

pub(crate) fn build_four_machine_active_normal_32_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_four_machine_prepared_normal_32_start_session(session_id);

    session.activate_secondary_normal_transfer(1, 256).unwrap();
    session.activate_secondary_normal_transfer(2, 256).unwrap();
    session.activate_secondary_normal_transfer(3, 256).unwrap();

    session
}

pub(crate) fn build_three_machine_normal_8_inflight_session(session_id: SessionId) -> GbaLinkedSession {
    build_normal_8_inflight_session(session_id, &[(0x11, 0x4082), (0x22, 0x4000), (0x33, 0x4000)])
}

pub(crate) fn build_four_machine_normal_8_inflight_session(session_id: SessionId) -> GbaLinkedSession {
    build_normal_8_inflight_session(session_id, &[(0x11, 0x4082), (0x22, 0x4000), (0x33, 0x4000), (0x44, 0x4000)])
}

pub(crate) fn build_three_machine_normal_32_inflight_session(session_id: SessionId) -> GbaLinkedSession {
    build_normal_32_inflight_session(
        session_id,
        &[
            (0x1122_3344, 0x5082),
            (0x5566_7788, 0x5000),
            (0x99AA_BBCC, 0x5000),
        ],
    )
}

pub(crate) fn build_four_machine_normal_32_inflight_session(session_id: SessionId) -> GbaLinkedSession {
    build_normal_32_inflight_session(
        session_id,
        &[
            (0x1122_3344, 0x5082),
            (0x5566_7788, 0x5000),
            (0x99AA_BBCC, 0x5000),
            (0xDDEE_FF00, 0x5000),
        ],
    )
}

pub(crate) fn build_three_machine_normal_8_session_after_zero_cycle_propagation(session_id: SessionId) -> GbaLinkedSession {
    build_normal_8_session_after_zero_cycle_propagation(session_id, &[(0x11, 0x4082), (0x22, 0x4000), (0x33, 0x4000)])
}

pub(crate) fn build_four_machine_normal_8_session_after_zero_cycle_propagation(session_id: SessionId) -> GbaLinkedSession {
    build_normal_8_session_after_zero_cycle_propagation(session_id, &[(0x11, 0x4082), (0x22, 0x4000), (0x33, 0x4000), (0x44, 0x4000)])
}

pub(crate) fn build_three_machine_normal_32_session_after_zero_cycle_propagation(session_id: SessionId) -> GbaLinkedSession {
    build_normal_32_session_after_zero_cycle_propagation(
        session_id,
        &[
            (0x1122_3344, 0x5082),
            (0x5566_7788, 0x5000),
            (0x99AA_BBCC, 0x5000),
        ],
    )
}

pub(crate) fn build_four_machine_normal_32_session_after_zero_cycle_propagation(session_id: SessionId) -> GbaLinkedSession {
    build_normal_32_session_after_zero_cycle_propagation(
        session_id,
        &[
            (0x1122_3344, 0x5082),
            (0x5566_7788, 0x5000),
            (0x99AA_BBCC, 0x5000),
            (0xDDEE_FF00, 0x5000),
        ],
    )
}

pub(crate) fn active_multiplayer_cycle_count(machine: &GbaMachine) -> u32 {
    match machine.active_serial_transfer().unwrap().unwrap() {
        GbaSerialTransferRequest::Multiplayer { total_cycle_count, .. } => total_cycle_count,
        GbaSerialTransferRequest::Normal8 { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
            panic!("expected an active multiplayer transfer")
        }
    }
}

pub(crate) fn active_multiplayer_remaining_cycle_count(machine: &GbaMachine) -> u32 {
    match machine.active_serial_transfer().unwrap().unwrap() {
        GbaSerialTransferRequest::Multiplayer { remaining_cycle_count, .. } => remaining_cycle_count,
        GbaSerialTransferRequest::Normal8 { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
            panic!("expected an active multiplayer transfer")
        }
    }
}

pub(crate) fn active_normal_cycle_count(
    machine: &GbaMachine,
    transfer_mode: GbaSerialMode,
) -> u32 {
    match (machine.active_serial_transfer().unwrap().unwrap(), transfer_mode) {
        (GbaSerialTransferRequest::Normal8 { total_cycle_count, .. }, GbaSerialMode::Normal8)
        | (GbaSerialTransferRequest::Normal32 { total_cycle_count, .. }, GbaSerialMode::Normal32) => total_cycle_count,
        (GbaSerialTransferRequest::Multiplayer { .. }, _) => panic!("expected an active normal transfer"),
        (active_transfer, _) => panic!("expected an active {:?} transfer, but found {:?}", transfer_mode, active_transfer),
    }
}

pub(crate) fn active_normal_remaining_cycle_count(
    machine: &GbaMachine,
    transfer_mode: GbaSerialMode,
) -> u32 {
    match (machine.active_serial_transfer().unwrap().unwrap(), transfer_mode) {
        (GbaSerialTransferRequest::Normal8 { remaining_cycle_count, .. }, GbaSerialMode::Normal8)
        | (GbaSerialTransferRequest::Normal32 { remaining_cycle_count, .. }, GbaSerialMode::Normal32) => remaining_cycle_count,
        (GbaSerialTransferRequest::Multiplayer { .. }, _) => panic!("expected an active normal transfer"),
        (active_transfer, _) => panic!("expected an active {:?} transfer, but found {:?}", transfer_mode, active_transfer),
    }
}

fn build_normal_8_inflight_session(
    session_id: SessionId,
    port_configurations: &[(u8, u16)],
) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, port_configurations.len()).unwrap();

    for (console_index, (send_data, serial_control_value)) in port_configurations.iter().enumerate() {
        configure_normal_8_port(&mut session, console_index, *send_data, *serial_control_value);
    }
    session.step(1).unwrap();

    session
}

fn build_normal_8_session_after_zero_cycle_propagation(
    session_id: SessionId,
    port_configurations: &[(u8, u16)],
) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, port_configurations.len()).unwrap();

    for (console_index, (send_data, serial_control_value)) in port_configurations.iter().enumerate() {
        configure_normal_8_port(&mut session, console_index, *send_data, *serial_control_value);
    }

    let propagation_step_outcome = session.step(0).unwrap();
    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    session
}

fn build_normal_32_inflight_session(
    session_id: SessionId,
    port_configurations: &[(u32, u16)],
) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, port_configurations.len()).unwrap();

    for (console_index, (send_data, serial_control_value)) in port_configurations.iter().enumerate() {
        configure_normal_32_port(&mut session, console_index, *send_data, *serial_control_value);
    }
    session.step(1).unwrap();

    session
}

fn build_normal_32_session_after_zero_cycle_propagation(
    session_id: SessionId,
    port_configurations: &[(u32, u16)],
) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, port_configurations.len()).unwrap();

    for (console_index, (send_data, serial_control_value)) in port_configurations.iter().enumerate() {
        configure_normal_32_port(&mut session, console_index, *send_data, *serial_control_value);
    }

    let propagation_step_outcome = session.step(0).unwrap();
    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(
        !propagation_step_outcome
            .normal_link_step_outcome()
            .completed_transfer()
    );

    session
}

fn build_prepared_multiplayer_start_session(
    session_id: SessionId,
    port_configurations: &[(u16, u16)],
) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, port_configurations.len()).unwrap();

    for (console_index, (send_data, serial_control_value)) in port_configurations.iter().enumerate() {
        configure_multiplayer_port(&mut session, console_index, *send_data, *serial_control_value);
    }

    session
}

fn build_prepared_normal_8_start_session(
    session_id: SessionId,
    port_configurations: &[(u8, u16)],
) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, port_configurations.len()).unwrap();

    for (console_index, (send_data, serial_control_value)) in port_configurations.iter().enumerate() {
        configure_normal_8_port(&mut session, console_index, *send_data, *serial_control_value);
    }

    session
}

fn build_prepared_normal_32_start_session(
    session_id: SessionId,
    port_configurations: &[(u32, u16)],
) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, port_configurations.len()).unwrap();

    for (console_index, (send_data, serial_control_value)) in port_configurations.iter().enumerate() {
        configure_normal_32_port(&mut session, console_index, *send_data, *serial_control_value);
    }

    session
}
