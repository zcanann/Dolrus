use super::gba_linked_session_test_support::*;

#[test]
fn step_rejects_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress() {
    let session_id = SessionId(33);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.step(1).unwrap();

    session.write_serial_mode_control(1, 0xC000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 switch serial mode from Multiplayer to JoyBus while a linked Multiplayer transfer was in progress"
    );
}

#[test]
fn step_rejects_third_machine_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress() {
    let mut session = build_three_machine_multiplayer_inflight_session(SessionId(152));

    session.write_serial_mode_control(2, 0xC000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 2 switch serial mode from Multiplayer to JoyBus while a linked Multiplayer transfer was in progress"
    );
}

#[test]
fn step_rejects_fourth_machine_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress() {
    let mut session = build_four_machine_multiplayer_inflight_session(SessionId(155));

    session.write_serial_mode_control(3, 0xC000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 3 switch serial mode from Multiplayer to JoyBus while a linked Multiplayer transfer was in progress"
    );
}

#[test]
fn step_rejects_mode_switches_while_a_linked_normal_transfer_is_in_progress() {
    let session_id = SessionId(124);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    session.step(1).unwrap();

    session.write_serial_mode_control(1, 0xC000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 switch serial mode from Normal32 to JoyBus while a linked Normal32 transfer was in progress"
    );
}

#[test]
fn step_rejects_third_machine_mode_switches_while_a_linked_normal_transfer_is_in_progress() {
    let mut session = build_three_machine_normal_32_inflight_session(SessionId(149));

    session.write_serial_mode_control(2, 0xC000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 2 switch serial mode from Normal32 to JoyBus while a linked Normal32 transfer was in progress"
    );
}

#[test]
fn step_rejects_fourth_machine_mode_switches_while_a_linked_normal_transfer_is_in_progress() {
    let mut session = build_four_machine_normal_32_inflight_session(SessionId(156));

    session.write_serial_mode_control(3, 0xC000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 3 switch serial mode from Normal32 to JoyBus while a linked Normal32 transfer was in progress"
    );
}

#[test]
fn step_rejects_cleared_linked_transfers_before_the_session_owner_completes_them() {
    let session_id = SessionId(34);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    session.step(1).unwrap();

    session.write_serial_control(1, 0x4000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed only 1 of 2 attached machines still reporting an in-flight Normal8 transfer before the session owner completed it"
    );
}

#[test]
fn step_rejects_third_machine_cleared_linked_normal_transfers_before_the_session_owner_completes_them() {
    let mut session = build_three_machine_normal_8_inflight_session(SessionId(150));

    session.write_serial_control(2, 0x4000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed only 2 of 3 attached machines still reporting an in-flight Normal8 transfer before the session owner completed it"
    );
}

#[test]
fn step_rejects_fourth_machine_cleared_linked_normal_transfers_before_the_session_owner_completes_them() {
    let mut session = build_four_machine_normal_8_inflight_session(SessionId(157));

    session.write_serial_control(3, 0x4000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed only 3 of 4 attached machines still reporting an in-flight Normal8 transfer before the session owner completed it"
    );
}

#[test]
fn step_rejects_fully_cleared_linked_normal_transfers_before_the_session_owner_completes_them() {
    let session_id = SessionId(125);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    session.step(1).unwrap();

    session.write_serial_control(0, 0x4002).unwrap();
    session.write_serial_control(1, 0x4000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed an in-flight Normal8 transfer disappear before the session owner completed it"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_fully_cleared_three_machine_linked_normal_transfers_before_the_session_owner_completes_them() {
    let mut session = build_three_machine_normal_8_inflight_session(SessionId(151));

    session.write_serial_control(0, 0x4002).unwrap();
    session.write_serial_control(1, 0x4000).unwrap();
    session.write_serial_control(2, 0x4000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed an in-flight Normal8 transfer disappear before the session owner completed it"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_fully_cleared_four_machine_linked_normal_transfers_before_the_session_owner_completes_them() {
    let mut session = build_four_machine_normal_8_inflight_session(SessionId(158));

    session.write_serial_control(0, 0x4002).unwrap();
    session.write_serial_control(1, 0x4000).unwrap();
    session.write_serial_control(2, 0x4000).unwrap();
    session.write_serial_control(3, 0x4000).unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed an in-flight Normal8 transfer disappear before the session owner completed it"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(3).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    let session_id = SessionId(122);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.step(1).unwrap();

    session
        .finish_serial_transfer(
            1,
            emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0xFFFF, 0xFFFF],
            },
            None,
        )
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed only 1 of 2 attached machines still reporting an in-flight Multiplayer transfer before the session owner completed it"
    );
    assert!(
        session
            .machine(0)
            .unwrap()
            .active_serial_transfer()
            .unwrap()
            .is_some()
    );
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_third_machine_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    let mut session = build_three_machine_multiplayer_inflight_session(SessionId(153));

    session
        .finish_serial_transfer(
            2,
            emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0x3333, 0xFFFF],
            },
            None,
        )
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed only 2 of 3 attached machines still reporting an in-flight Multiplayer transfer before the session owner completed it"
    );
    assert!(
        session
            .machine(0)
            .unwrap()
            .active_serial_transfer()
            .unwrap()
            .is_some()
    );
    assert!(
        session
            .machine(1)
            .unwrap()
            .active_serial_transfer()
            .unwrap()
            .is_some()
    );
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_fourth_machine_partially_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    let mut session = build_four_machine_multiplayer_inflight_session(SessionId(159));

    session
        .finish_serial_transfer(
            3,
            emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0x3333, 0x4444],
            },
            None,
        )
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed only 3 of 4 attached machines still reporting an in-flight Multiplayer transfer before the session owner completed it"
    );
    assert!(
        session
            .machine(0)
            .unwrap()
            .active_serial_transfer()
            .unwrap()
            .is_some()
    );
    assert!(
        session
            .machine(1)
            .unwrap()
            .active_serial_transfer()
            .unwrap()
            .is_some()
    );
    assert!(
        session
            .machine(2)
            .unwrap()
            .active_serial_transfer()
            .unwrap()
            .is_some()
    );
    assert_eq!(session.machine(3).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_fully_cleared_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    let session_id = SessionId(123);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    session.step(1).unwrap();

    session
        .finish_serial_transfer(
            0,
            emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0xFFFF, 0xFFFF],
            },
            None,
        )
        .unwrap();
    session
        .finish_serial_transfer(
            1,
            emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                received_data: [0x1111, 0x2222, 0xFFFF, 0xFFFF],
            },
            None,
        )
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed an in-flight Multiplayer transfer disappear before the session owner completed it"
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
}

fn build_three_machine_normal_8_inflight_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
    session.step(1).unwrap();

    session
}

#[test]
fn step_rejects_fully_cleared_four_machine_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    let mut session = build_four_machine_multiplayer_inflight_session(SessionId(160));

    for machine_index in 0..4 {
        session
            .finish_serial_transfer(
                machine_index,
                emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                    received_data: [0x1111, 0x2222, 0x3333, 0x4444],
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
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(3).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_rejects_fully_cleared_three_machine_linked_multiplayer_transfers_before_the_session_owner_completes_them() {
    let mut session = build_three_machine_multiplayer_inflight_session(SessionId(154));

    for machine_index in 0..3 {
        session
            .finish_serial_transfer(
                machine_index,
                emulation_gba_serial::GbaSerialTransferCompletion::Multiplayer {
                    received_data: [0x1111, 0x2222, 0x3333, 0xFFFF],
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
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

fn build_three_machine_normal_32_inflight_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);
    session.step(1).unwrap();

    session
}

fn build_four_machine_normal_8_inflight_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_normal_8_port(&mut session, 0, 0x11, 0x4082);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    configure_normal_8_port(&mut session, 2, 0x33, 0x4000);
    configure_normal_8_port(&mut session, 3, 0x44, 0x4000);
    session.step(1).unwrap();

    session
}

fn build_four_machine_normal_32_inflight_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5082);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    configure_normal_32_port(&mut session, 2, 0x99AA_BBCC, 0x5000);
    configure_normal_32_port(&mut session, 3, 0xDDEE_FF00, 0x5000);
    session.step(1).unwrap();

    session
}

fn build_three_machine_multiplayer_inflight_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
    session.step(1).unwrap();

    session
}

fn build_four_machine_multiplayer_inflight_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = GbaLinkedSession::new(session_id, 4).unwrap();

    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2082);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2002);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2002);
    configure_multiplayer_port(&mut session, 3, 0x4444, 0x2002);
    session.step(1).unwrap();

    session
}
