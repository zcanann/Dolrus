use super::super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_normal_transfer_mode_mismatches_before_machine_state_advances() {
    let session_id = SessionId(29);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_8_port(&mut session, 1, 0x55, 0x4000);

    let step_error = session.step(128).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot coordinate an active Normal32 transfer because machine 1 is configured for Normal8"
    );
    assert_eq!(
        session.machine(0).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal32 {
            send_data: 0x1122_3344,
            remaining_cycle_count: 256,
            total_cycle_count: 256,
        })
    );
}

#[test]
fn step_rejects_second_machine_normal_8_mode_mismatches_before_machine_state_advances_in_three_machine_sessions() {
    run_normal_8_mode_mismatch_before_machine_state_advances_test(SessionId(626), 3, 1, 0x5566_7788, build_three_machine_prepared_normal_8_start_session);
}

#[test]
fn step_rejects_third_machine_normal_8_mode_mismatches_before_machine_state_advances_in_four_machine_sessions() {
    run_normal_8_mode_mismatch_before_machine_state_advances_test(SessionId(627), 4, 2, 0x99AA_BBCC, build_four_machine_prepared_normal_8_start_session);
}

#[test]
fn step_rejects_second_machine_normal_32_mode_mismatches_before_machine_state_advances_in_three_machine_sessions() {
    run_normal_32_mode_mismatch_before_machine_state_advances_test(SessionId(628), 3, 1, 0x22, build_three_machine_prepared_normal_32_start_session);
}

#[test]
fn step_rejects_third_machine_normal_32_mode_mismatches_before_machine_state_advances_in_four_machine_sessions() {
    run_normal_32_mode_mismatch_before_machine_state_advances_test(SessionId(629), 4, 2, 0x33, build_four_machine_prepared_normal_32_start_session);
}

#[test]
fn step_rejects_secondary_started_normal_transfers_before_machine_state_advances() {
    let session_id = SessionId(30);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4000);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4082);

    let step_error = session.step(64).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a linked Normal8 transfer because machine 1 became active before machine 0"
    );
    assert_eq!(
        session.machine(1).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x22,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
}

#[test]
fn step_rejects_second_machine_started_normal_transfers_before_machine_0_state_advances_in_three_machine_sessions() {
    run_guest_started_normal_transfer_before_machine_0_state_advances_test(SessionId(473), 3, 1, build_three_machine_prepared_normal_8_start_session);
}

#[test]
fn step_rejects_second_machine_started_normal_transfers_before_machine_0_state_advances_in_four_machine_sessions() {
    run_guest_started_normal_transfer_before_machine_0_state_advances_test(SessionId(474), 4, 1, build_four_machine_prepared_normal_8_start_session);
}

#[test]
fn step_rejects_third_machine_started_normal_transfers_before_machine_0_state_advances_in_three_machine_sessions() {
    run_guest_started_normal_transfer_before_machine_0_state_advances_test(SessionId(563), 3, 2, build_three_machine_prepared_normal_8_start_session);
}

#[test]
fn step_rejects_third_machine_started_normal_transfers_before_machine_0_state_advances_in_four_machine_sessions() {
    run_guest_started_normal_transfer_before_machine_0_state_advances_test(SessionId(564), 4, 2, build_four_machine_prepared_normal_8_start_session);
}

#[test]
fn step_rejects_fourth_machine_started_normal_transfers_before_machine_0_state_advances() {
    run_guest_started_normal_transfer_before_machine_0_state_advances_test(SessionId(181), 4, 3, build_four_machine_prepared_normal_8_start_session);
}

#[test]
fn step_rejects_second_machine_partially_started_normal_transfers_before_start_propagation_in_three_machine_sessions() {
    run_partially_started_normal_transfer_before_start_propagation_test(SessionId(475), 3, 1, build_three_machine_prepared_normal_8_start_session);
}

#[test]
fn step_rejects_second_machine_partially_started_normal_transfers_before_start_propagation_in_four_machine_sessions() {
    run_partially_started_normal_transfer_before_start_propagation_test(SessionId(476), 4, 1, build_four_machine_prepared_normal_8_start_session);
}

#[test]
fn step_rejects_third_machine_partially_started_normal_transfers_before_start_propagation_in_three_machine_sessions() {
    run_partially_started_normal_transfer_before_start_propagation_test(SessionId(565), 3, 2, build_three_machine_prepared_normal_8_start_session);
}

#[test]
fn step_rejects_third_machine_partially_started_normal_transfers_before_start_propagation_in_four_machine_sessions() {
    run_partially_started_normal_transfer_before_start_propagation_test(SessionId(566), 4, 2, build_four_machine_prepared_normal_8_start_session);
}

#[test]
fn step_rejects_partially_started_normal_transfers_before_start_propagation() {
    let session_id = SessionId(141);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
    session.activate_secondary_normal_transfer(1, 64).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed 2 active Normal8 transfers across 3 attached machines; expected either only machine 0 to be active before propagation or all machines to be active after propagation"
    );
    assert_eq!(
        session.machine(0).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x11,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
    assert_eq!(
        session.machine(1).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x22,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_fourth_machine_partially_started_normal_transfers_before_start_propagation() {
    run_partially_started_normal_transfer_before_start_propagation_test(SessionId(182), 4, 3, build_four_machine_prepared_normal_8_start_session);
}

#[test]
fn step_rejects_primary_normal_transfer_start_after_machine_0_advanced_its_countdown() {
    let session_id = SessionId(106);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

    assert!(!session.advance_serial_transfer_cycles(0, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a linked Normal8 transfer start after machine 0 has already advanced its countdown"
    );
    assert_eq!(active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8), 63);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_primary_normal_transfer_start_after_machine_0_advanced_its_countdown_in_three_machine_sessions() {
    run_primary_normal_transfer_start_after_machine_0_advanced_its_countdown_test(
        SessionId(567),
        3,
        GbaSerialMode::Normal8,
        63,
        build_three_machine_prepared_normal_8_start_session,
    );
}

#[test]
fn step_rejects_primary_normal_transfer_start_after_machine_0_advanced_its_countdown_in_four_machine_sessions() {
    run_primary_normal_transfer_start_after_machine_0_advanced_its_countdown_test(
        SessionId(568),
        4,
        GbaSerialMode::Normal8,
        63,
        build_four_machine_prepared_normal_8_start_session,
    );
}

#[test]
fn step_rejects_guest_started_normal_8_transfer_when_machine_0_completes_it_within_same_machine_step() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-same-step-guest-completion-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(239);
            let guest_start_bios = build_serial_control_write_test_bios(0x4082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_normal_8_port(&mut session, 0, 0x11, 0x4000);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

            let step_error = session.step(1024).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session cannot propagate a linked Normal8 transfer after machine 0 completed its countdown within the same machine step"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x11,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_guest_started_normal_transfer_before_machine_0_state_advances_test(
    session_id: SessionId,
    attached_machine_count: usize,
    guest_started_machine_index: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    session.write_serial_control(0, 0x4000).unwrap();
    session
        .write_serial_control(guest_started_machine_index, 0x4082)
        .unwrap();

    let step_error = session.step(64).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!("gba linked session cannot propagate a linked Normal8 transfer because machine {guest_started_machine_index} became active before machine 0")
    );
    for machine_index in 0..attached_machine_count {
        let expected_transfer = if machine_index == guest_started_machine_index {
            Some(GbaSerialTransferRequest::Normal8 {
                send_data: ((machine_index + 1) as u8) * 0x11,
                remaining_cycle_count: 64,
                total_cycle_count: 64,
            })
        } else {
            None
        };
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap(),
            expected_transfer
        );
    }
}

fn run_normal_8_mode_mismatch_before_machine_state_advances_test(
    session_id: SessionId,
    attached_machine_count: usize,
    mismatched_machine_index: usize,
    mismatched_send_data: u32,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    configure_normal_32_port(&mut session, mismatched_machine_index, mismatched_send_data, 0x5000);

    let step_error = session.step(64).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!("gba linked session cannot coordinate an active Normal8 transfer because machine {mismatched_machine_index} is configured for Normal32")
    );
    assert_eq!(
        session.machine(0).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x11,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
    for machine_index in 1..attached_machine_count {
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap(),
            None
        );
    }
    assert_eq!(
        session
            .machine(mismatched_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .mode(),
        GbaSerialMode::Normal32
    );
}

fn run_normal_32_mode_mismatch_before_machine_state_advances_test(
    session_id: SessionId,
    attached_machine_count: usize,
    mismatched_machine_index: usize,
    mismatched_send_data: u8,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    configure_normal_8_port(&mut session, mismatched_machine_index, mismatched_send_data, 0x4000);

    let step_error = session.step(256).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!("gba linked session cannot coordinate an active Normal32 transfer because machine {mismatched_machine_index} is configured for Normal8")
    );
    assert_eq!(
        session.machine(0).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal32 {
            send_data: 0x1122_3344,
            remaining_cycle_count: 256,
            total_cycle_count: 256,
        })
    );
    for machine_index in 1..attached_machine_count {
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap(),
            None
        );
    }
    assert_eq!(
        session
            .machine(mismatched_machine_index)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .mode(),
        GbaSerialMode::Normal8
    );
}

fn run_partially_started_normal_transfer_before_start_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    diverged_machine_index: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    session
        .activate_secondary_normal_transfer(diverged_machine_index, 64)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed 2 active Normal8 transfers across {attached_machine_count} attached machines; expected either only machine 0 to be active before propagation or all machines to be active after propagation"
        )
    );
    assert_eq!(
        session.machine(0).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x11,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
    for machine_index in 1..attached_machine_count {
        let expected_transfer = if machine_index == diverged_machine_index {
            Some(GbaSerialTransferRequest::Normal8 {
                send_data: ((machine_index + 1) as u8) * 0x11,
                remaining_cycle_count: 64,
                total_cycle_count: 64,
            })
        } else {
            None
        };
        assert_eq!(
            session
                .machine(machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap(),
            expected_transfer
        );
    }
}

#[test]
fn step_rejects_primary_normal_32_transfer_start_after_machine_0_advanced_its_countdown() {
    let session_id = SessionId(237);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

    assert!(!session.advance_serial_transfer_cycles(0, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a linked Normal32 transfer start after machine 0 has already advanced its countdown"
    );
    assert_eq!(active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32), 255);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_primary_normal_32_transfer_start_after_machine_0_advanced_its_countdown_in_three_machine_sessions() {
    run_primary_normal_transfer_start_after_machine_0_advanced_its_countdown_test(
        SessionId(569),
        3,
        GbaSerialMode::Normal32,
        255,
        build_three_machine_prepared_normal_32_start_session,
    );
}

#[test]
fn step_rejects_primary_normal_32_transfer_start_after_machine_0_advanced_its_countdown_in_four_machine_sessions() {
    run_primary_normal_transfer_start_after_machine_0_advanced_its_countdown_test(
        SessionId(570),
        4,
        GbaSerialMode::Normal32,
        255,
        build_four_machine_prepared_normal_32_start_session,
    );
}

fn run_primary_normal_transfer_start_after_machine_0_advanced_its_countdown_test(
    session_id: SessionId,
    attached_machine_count: usize,
    transfer_mode: GbaSerialMode,
    expected_primary_remaining_cycle_count: u32,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    assert!(!session.advance_serial_transfer_cycles(0, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!("gba linked session cannot propagate a linked {transfer_mode:?} transfer start after machine 0 has already advanced its countdown")
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(0).unwrap(), transfer_mode),
        expected_primary_remaining_cycle_count
    );
    for secondary_machine_index in 1..attached_machine_count {
        assert_eq!(
            session
                .machine(secondary_machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap(),
            None
        );
    }
}

#[test]
fn step_rejects_guest_started_normal_32_transfer_when_machine_0_completes_it_within_same_machine_step() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-same-step-guest-completion-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(240);
            let guest_start_bios = build_serial_control_write_test_bios(0x5082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                ],
            )
            .unwrap();

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5000);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

            let step_error = session.step(1024).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session cannot propagate a linked Normal32 transfer after machine 0 completed its countdown within the same machine step"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x1122_3344,
                    remaining_cycle_count: 0,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
        })
        .unwrap()
        .join()
        .unwrap();
}
