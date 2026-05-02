use super::gba_linked_session_test_support::*;

#[test]
fn single_machine_session_does_not_require_a_conservative_cross_machine_window() {
    let session = GbaLinkedSession::new(SessionId(311), 1).unwrap();

    assert!(!session.requires_conservative_step_window().unwrap());
    assert_eq!(session.quiet_step_window_cycle_limit().unwrap(), Some(u32::MAX));
}

#[test]
fn multi_machine_idle_multiplayer_session_stays_conservative_until_guest_start_countdown_is_accounted() {
    let mut session = GbaLinkedSession::new(SessionId(312), 4).unwrap();
    configure_multiplayer_port(&mut session, 0, 0x1111, 0x2000);
    configure_multiplayer_port(&mut session, 1, 0x2222, 0x2000);
    configure_multiplayer_port(&mut session, 2, 0x3333, 0x2000);
    configure_multiplayer_port(&mut session, 3, 0x4444, 0x2000);

    assert!(session.requires_conservative_step_window().unwrap());
    assert_eq!(session.quiet_step_window_cycle_limit().unwrap(), None);
}

#[test]
fn normal_serial_start_deadline_uses_fastest_possible_start_timing() {
    let mut session = GbaLinkedSession::new(SessionId(314), 2).unwrap();
    configure_normal_8_port(&mut session, 0, 0x11, 0x4000);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);

    assert!(!session.requires_conservative_step_window().unwrap());
    assert_eq!(session.quiet_step_window_cycle_limit().unwrap(), Some(63));
}

#[test]
fn pending_joybus_host_work_requires_a_conservative_window() {
    let mut session = GbaLinkedSession::new(SessionId(313), 2).unwrap();
    configure_pending_game_boy_player_joybus_transfer(&mut session, 0, 0x1122_3344);

    assert!(session.requires_conservative_step_window().unwrap());
    assert_eq!(session.quiet_step_window_cycle_limit().unwrap(), None);
}

#[test]
fn guest_started_normal_8_transfer_ready_cycle_is_stable_under_proven_step_window() {
    let exact_cycle = guest_started_normal_8_transfer_ready_cycle(SessionId(315), 1);
    let proven_window_cycle = guest_started_normal_8_transfer_ready_cycle(SessionId(316), 63);

    assert_eq!(proven_window_cycle, exact_cycle);
}

#[test]
fn guest_started_normal_32_transfer_ready_cycle_is_stable_under_proven_step_window() {
    let exact_cycle = guest_started_normal_32_transfer_ready_cycle(SessionId(317), 1);
    let proven_window_cycle = guest_started_normal_32_transfer_ready_cycle(SessionId(318), 255);

    assert_eq!(proven_window_cycle, exact_cycle);
}

fn guest_started_normal_8_transfer_ready_cycle(
    session_id: SessionId,
    step_window_cycle_count: u32,
) -> u32 {
    let mut session = build_guest_started_normal_8_session(session_id);
    guest_started_normal_transfer_ready_cycle(&mut session, GbaSerialMode::Normal8, step_window_cycle_count)
}

fn guest_started_normal_32_transfer_ready_cycle(
    session_id: SessionId,
    step_window_cycle_count: u32,
) -> u32 {
    let mut session = build_guest_started_normal_32_session(session_id);
    guest_started_normal_transfer_ready_cycle(&mut session, GbaSerialMode::Normal32, step_window_cycle_count)
}

fn guest_started_normal_transfer_ready_cycle(
    session: &mut GbaLinkedSession,
    transfer_mode: GbaSerialMode,
    step_window_cycle_count: u32,
) -> u32 {
    let mut elapsed_cycle_count = 0;
    for _step_index in 0..128 {
        let step_outcome = session.step(step_window_cycle_count).unwrap();
        elapsed_cycle_count += step_window_cycle_count;
        if !step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
        {
            continue;
        }

        assert!(!step_outcome.normal_link_step_outcome().completed_transfer());
        let coordinated_transfer_remaining_cycle_count = active_normal_remaining_cycle_count(session.machine(0).unwrap(), transfer_mode);
        for machine_index in 0..2 {
            assert_eq!(
                active_normal_remaining_cycle_count(session.machine(machine_index).unwrap(), transfer_mode),
                coordinated_transfer_remaining_cycle_count
            );
        }

        return elapsed_cycle_count + coordinated_transfer_remaining_cycle_count;
    }

    panic!("expected guest execution to expose a fresh {transfer_mode:?} transfer under step window {step_window_cycle_count}");
}

fn build_guest_started_normal_8_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_guest_started_session(session_id, 2, 0x4082);
    configure_normal_8_port(&mut session, 0, 0x11, 0x4000);
    configure_normal_8_port(&mut session, 1, 0x22, 0x4000);
    session
}

fn build_guest_started_normal_32_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_guest_started_session(session_id, 2, 0x5082);
    configure_normal_32_port(&mut session, 0, 0x1122_3344, 0x5000);
    configure_normal_32_port(&mut session, 1, 0x5566_7788, 0x5000);
    session
}

fn build_guest_started_session(
    session_id: SessionId,
    machine_count: usize,
    guest_start_control_value: u16,
) -> GbaLinkedSession {
    let guest_start_bios = build_serial_control_write_test_bios(guest_start_control_value);
    let branch_to_self_bios = build_branch_to_self_test_bios();
    let mut program_load_requests = Vec::with_capacity(machine_count);
    program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&guest_start_bios));
    for _secondary_machine_index in 1..machine_count {
        program_load_requests.push(GbaProgramLoadRequest::new().with_bios_bytes(&branch_to_self_bios));
    }

    GbaLinkedSession::from_program_load_requests(session_id, &program_load_requests).unwrap()
}
