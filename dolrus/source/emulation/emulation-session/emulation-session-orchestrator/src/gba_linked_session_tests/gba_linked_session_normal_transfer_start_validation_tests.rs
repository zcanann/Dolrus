use super::gba_linked_session_test_support::*;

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
fn step_rejects_diverged_normal_remaining_cycle_counts_when_all_transfers_are_already_active_before_tracking() {
    let session_id = SessionId(142);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    session.activate_secondary_normal_transfer(1, 64).unwrap();

    assert!(!session.advance_serial_transfer_cycles(1, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected machine 1 to expose Normal8 remaining cycle count 64, but found 63"
    );
    assert_eq!(active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8), 64);
    assert_eq!(active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8), 63);
}

#[test]
fn step_rejects_fourth_machine_diverged_normal_remaining_cycle_counts_when_all_transfers_are_already_active_before_tracking() {
    let mut session = build_four_machine_active_normal_8_start_session(SessionId(183));

    let expected_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);

    assert!(!session.advance_serial_transfer_cycles(3, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session expected machine 3 to expose Normal8 remaining cycle count {expected_remaining_cycle_count}, but found {}",
            expected_remaining_cycle_count - 1
        )
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(3).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count - 1
    );
}

#[test]
fn step_rejects_diverged_normal_transfer_cycle_counts_when_all_transfers_are_already_active_before_tracking() {
    let session_id = SessionId(143);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    session.activate_secondary_normal_transfer(1, 2048).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected machine 1 to expose Normal32 transfer cycle count 256, but found 2048"
    );
    assert_eq!(active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32), 2048);
}

#[test]
fn step_rejects_fourth_machine_diverged_normal_transfer_cycle_counts_when_all_transfers_are_already_active_before_tracking() {
    let mut session = build_four_machine_prepared_normal_32_start_session(SessionId(184));

    let primary_transfer_cycle_count = active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32);

    session
        .activate_secondary_normal_transfer(1, primary_transfer_cycle_count)
        .unwrap();
    session
        .activate_secondary_normal_transfer(2, primary_transfer_cycle_count)
        .unwrap();
    session.activate_secondary_normal_transfer(3, 2048).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected machine 3 to expose Normal32 transfer cycle count 256, but found 2048"
    );
    assert_eq!(active_normal_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_cycle_count(session.machine(2).unwrap(), GbaSerialMode::Normal32), 256);
    assert_eq!(active_normal_cycle_count(session.machine(3).unwrap(), GbaSerialMode::Normal32), 2048);
}

#[test]
fn step_rejects_diverged_normal_remaining_cycle_counts_after_propagation() {
    let session_id = SessionId(107);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

    let propagation_step_outcome = session.step(1).unwrap();

    assert!(
        propagation_step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );

    let expected_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8);
    assert_eq!(expected_remaining_cycle_count, 63);
    assert!(!session.advance_serial_transfer_cycles(1, 1).unwrap());

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        format!(
            "gba linked session observed machine 1 mutate its in-flight Normal8 transfer from Normal8 {{ send_data: 34, remaining_cycle_count: {expected_remaining_cycle_count}, total_cycle_count: 64 }} to Normal8 {{ send_data: 34, remaining_cycle_count: {}, total_cycle_count: 64 }} before the session owner completed it",
            expected_remaining_cycle_count - 1
        )
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(0).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count
    );
    assert_eq!(
        active_normal_remaining_cycle_count(session.machine(1).unwrap(), GbaSerialMode::Normal8),
        expected_remaining_cycle_count - 1
    );
}

#[test]
fn step_rejects_prepared_normal_8_send_data_mutated_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-guest-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(135);
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_serial_normal_8_data_write_test_bios(0x44)),
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_branch_to_self_test_bios()),
                ],
            )
            .unwrap();

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 0 mutate its prepared Normal8 send data from 17 to 68 before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x44,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x22,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .normal_8_data(),
                0x22
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_fourth_machine_prepared_normal_8_send_data_mutated_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-8-fourth-machine-guest-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(185);
            let mutated_send_data_bios = build_serial_normal_8_data_write_test_bios(0x55);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&mutated_send_data_bios),
                ],
            )
            .unwrap();

            configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
            configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
            configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
            configure_normal_8_port(&mut session, 3, 0x44, 0x4000);

            let step_error = session.step(64).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 3 mutate its prepared Normal8 send data from 68 to 85 before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x11,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x22,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session.machine(2).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x33,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session.machine(3).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal8 {
                    send_data: 0x55,
                    remaining_cycle_count: 0,
                    total_cycle_count: 64,
                })
            );
            assert_eq!(
                session
                    .machine(3)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .normal_8_data(),
                0x55
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

fn build_four_machine_prepared_normal_8_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
    configure_normal_8_port(&mut session, 3, 0x44, 0x4000);

    session
}

fn build_four_machine_active_normal_8_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_four_machine_prepared_normal_8_start_session(session_id);

    session.activate_secondary_normal_transfer(1, 64).unwrap();
    session.activate_secondary_normal_transfer(2, 64).unwrap();
    session.activate_secondary_normal_transfer(3, 64).unwrap();

    session
}

fn build_four_machine_prepared_normal_32_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);
    configure_normal_32_port(&mut session, 3, 0xDDEE_FF00, 0x5000);

    session
}

#[test]
fn step_rejects_prepared_normal_32_transfer_timing_reconfigured_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-guest-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(136);
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_branch_to_self_test_bios()),
                    GbaProgramLoadRequest::new().with_bios_bytes(&build_serial_control_write_test_bios(0x5082)),
                ],
            )
            .unwrap();

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);

            let step_error = session.step(256).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 1 mutate its prepared Normal32 transfer cycle count from 2048 to 256 before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x1122_3344,
                    remaining_cycle_count: 0,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x5566_7788,
                    remaining_cycle_count: 0,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .configured_transfer_cycle_count(),
                Some(256)
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_fourth_machine_prepared_normal_32_transfer_timing_reconfigured_by_guest_execution_before_completion() {
    std::thread::Builder::new()
        .name("emulation-session-normal-32-fourth-machine-guest-mutation-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(186);
            let reconfigured_timing_bios = build_serial_control_write_test_bios(0x5082);
            let branch_to_self_bios = build_branch_to_self_test_bios();
            let mut session = GbaLinkedSession::from_program_load_requests(
                session_id,
                &[
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios),
                    GbaProgramLoadRequest::new().with_bios_bytes(&reconfigured_timing_bios),
                ],
            )
            .unwrap();

            configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
            configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
            configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);
            configure_normal_32_port(&mut session, 3, 0xDDEE_FF00, 0x5000);

            let step_error = session.step(256).unwrap_err();

            assert_eq!(
                step_error.message(),
                "gba linked session observed machine 3 mutate its prepared Normal32 transfer cycle count from 2048 to 256 before the session owner completed it"
            );
            assert_eq!(
                session.machine(0).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x1122_3344,
                    remaining_cycle_count: 0,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(1).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x5566_7788,
                    remaining_cycle_count: 0,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(2).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0x99AA_BBCC,
                    remaining_cycle_count: 0,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session.machine(3).unwrap().active_serial_transfer().unwrap(),
                Some(GbaSerialTransferRequest::Normal32 {
                    send_data: 0xDDEE_FF00,
                    remaining_cycle_count: 0,
                    total_cycle_count: 256,
                })
            );
            assert_eq!(
                session
                    .machine(3)
                    .unwrap()
                    .serial_port_state()
                    .unwrap()
                    .configured_transfer_cycle_count(),
                Some(256)
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
