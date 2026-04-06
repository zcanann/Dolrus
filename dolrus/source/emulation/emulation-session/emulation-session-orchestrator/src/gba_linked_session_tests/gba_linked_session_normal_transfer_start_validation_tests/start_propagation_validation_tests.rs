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
    run_second_machine_started_normal_transfer_before_machine_0_state_advances_test(SessionId(473), 3, build_three_machine_prepared_normal_8_start_session);
}

#[test]
fn step_rejects_second_machine_started_normal_transfers_before_machine_0_state_advances_in_four_machine_sessions() {
    run_second_machine_started_normal_transfer_before_machine_0_state_advances_test(SessionId(474), 4, build_four_machine_prepared_normal_8_start_session);
}

#[test]
fn step_rejects_fourth_machine_started_normal_transfers_before_machine_0_state_advances() {
    let mut session = build_four_machine_prepared_normal_8_start_session(SessionId(181));

    session.write_serial_control(0, 0x4000).unwrap();
    session.write_serial_control(3, 0x4082).unwrap();

    let step_error = session.step(64).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a linked Normal8 transfer because machine 3 became active before machine 0"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(
        session.machine(3).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x44,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
}

#[test]
fn step_rejects_second_machine_partially_started_normal_transfers_before_start_propagation_in_three_machine_sessions() {
    run_second_machine_partially_started_normal_transfer_before_start_propagation_test(SessionId(475), 3, build_three_machine_prepared_normal_8_start_session);
}

#[test]
fn step_rejects_second_machine_partially_started_normal_transfers_before_start_propagation_in_four_machine_sessions() {
    run_second_machine_partially_started_normal_transfer_before_start_propagation_test(SessionId(476), 4, build_four_machine_prepared_normal_8_start_session);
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
    let mut session = build_four_machine_prepared_normal_8_start_session(SessionId(182));

    session.activate_secondary_normal_transfer(3, 64).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed 2 active Normal8 transfers across 4 attached machines; expected either only machine 0 to be active before propagation or all machines to be active after propagation"
    );
    assert_eq!(
        session.machine(0).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x11,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(
        session.machine(3).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x44,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );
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

fn run_second_machine_started_normal_transfer_before_machine_0_state_advances_test(
    session_id: SessionId,
    attached_machine_count: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    session.write_serial_control(0, 0x4000).unwrap();
    session.write_serial_control(1, 0x4082).unwrap();

    let step_error = session.step(64).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot propagate a linked Normal8 transfer because machine 1 became active before machine 0"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(
        session.machine(1).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x22,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );

    for inactive_machine_index in 2..attached_machine_count {
        assert_eq!(
            session
                .machine(inactive_machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap(),
            None
        );
    }
}

fn run_second_machine_partially_started_normal_transfer_before_start_propagation_test(
    session_id: SessionId,
    attached_machine_count: usize,
    build_session: fn(SessionId) -> GbaLinkedSession,
) {
    let mut session = build_session(session_id);

    session.activate_secondary_normal_transfer(1, 64).unwrap();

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
    assert_eq!(
        session.machine(1).unwrap().active_serial_transfer().unwrap(),
        Some(GbaSerialTransferRequest::Normal8 {
            send_data: 0x22,
            remaining_cycle_count: 64,
            total_cycle_count: 64,
        })
    );

    for inactive_machine_index in 2..attached_machine_count {
        assert_eq!(
            session
                .machine(inactive_machine_index)
                .unwrap()
                .active_serial_transfer()
                .unwrap(),
            None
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
