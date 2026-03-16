use common_types::FrameIndex;
use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
use emulation_gba_loader::{GbaProgramLoadRequest, GbaProgramLoader};
use emulation_gba_machine::{GbaMachine, GbaMachineBootPath};
use emulation_gba_serial::{GbaSerialJoybusCommand, GbaSerialMode, GbaSerialTransferRequest, GbaSerialUnsupportedActivity};
use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId};

use crate::{GbaLinkedSession, GbaLinkedSessionCompletedFrameEvent};

const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;

#[test]
fn new_session_tracks_gba_handles_and_synchronizes_multiplayer_topology() {
    let session_id = SessionId(23);
    let session = GbaLinkedSession::new(session_id, 3).unwrap();
    let topology_summary = session.topology_summary();

    assert_eq!(topology_summary.session_id(), session_id);
    assert_eq!(topology_summary.console_handles().len(), 3);
    assert_eq!(
        topology_summary.console_handles()[0],
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        topology_summary.console_handles()[1],
        ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(topology_summary.console_count_by_kind(ConsoleKind::GameBoyAdvance), 3);

    let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();

    assert_eq!(machine_0_state.mode(), GbaSerialMode::Gpio);
    assert_eq!(machine_0_state.multiplayer_device_id(), 0);
    assert_eq!(machine_0_state.connected_device_count(), 2);
    assert_eq!(machine_1_state.multiplayer_device_id(), 1);
    assert_eq!(machine_1_state.connected_device_count(), 2);
    assert_eq!(machine_2_state.multiplayer_device_id(), 2);
    assert_eq!(machine_2_state.connected_device_count(), 2);
    assert!(session.machine_load_report(0).unwrap().is_none());
    assert!(session.machine_load_report(1).unwrap().is_none());
    assert!(session.machine_load_report(2).unwrap().is_none());
}

#[test]
fn from_machines_tracks_gba_handles_and_synchronizes_multiplayer_topology() {
    let session_id = SessionId(89);
    let session = GbaLinkedSession::from_machines(session_id, vec![GbaMachine::new().unwrap(), GbaMachine::new().unwrap()]).unwrap();
    let topology_summary = session.topology_summary();

    assert_eq!(topology_summary.session_id(), session_id);
    assert_eq!(topology_summary.console_handles().len(), 2);
    assert_eq!(
        topology_summary.console_handles()[0],
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(
        topology_summary.console_handles()[1],
        ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(topology_summary.console_count_by_kind(ConsoleKind::GameBoyAdvance), 2);

    let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();

    assert_eq!(machine_0_state.mode(), GbaSerialMode::Gpio);
    assert_eq!(machine_0_state.multiplayer_device_id(), 0);
    assert_eq!(machine_0_state.connected_device_count(), 1);
    assert_eq!(machine_1_state.multiplayer_device_id(), 1);
    assert_eq!(machine_1_state.connected_device_count(), 1);
    assert!(session.machine_load_report(0).unwrap().is_none());
    assert!(session.machine_load_report(1).unwrap().is_none());
}

#[test]
fn from_loaded_machines_preserves_per_console_load_reports_and_synchronizes_multiplayer_topology() {
    std::thread::Builder::new()
        .name("emulation-session-loaded-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(90);
            let bios_bytes = vec![0u8; 0x0000_4000];
            let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
            let session = GbaLinkedSession::from_loaded_machines(
                session_id,
                vec![
                    GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes)).unwrap(),
                    GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes)).unwrap(),
                ],
            )
            .unwrap();

            let topology_summary = session.topology_summary();
            let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
            let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
            let machine_0_load_report = session.machine_load_report(0).unwrap().unwrap();
            let machine_1_load_report = session.machine_load_report(1).unwrap().unwrap();

            assert_eq!(topology_summary.session_id(), session_id);
            assert_eq!(topology_summary.console_handles().len(), 2);
            assert_eq!(
                topology_summary.console_handles()[0],
                ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
            );
            assert_eq!(
                topology_summary.console_handles()[1],
                ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
            );
            assert_eq!(machine_0_state.multiplayer_device_id(), 0);
            assert_eq!(machine_0_state.connected_device_count(), 1);
            assert_eq!(machine_1_state.multiplayer_device_id(), 1);
            assert_eq!(machine_1_state.connected_device_count(), 1);
            assert_eq!(machine_0_load_report.boot_path(), GbaMachineBootPath::Bios);
            assert!(machine_0_load_report.firmware_metadata().is_some());
            assert!(machine_0_load_report.cartridge_metadata().is_none());
            assert_eq!(machine_1_load_report.boot_path(), GbaMachineBootPath::Multiboot);
            assert!(machine_1_load_report.firmware_metadata().is_none());
            assert!(machine_1_load_report.cartridge_metadata().is_none());
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn from_optional_loaded_machines_preserves_sparse_load_reports_and_builds_blank_consoles() {
    std::thread::Builder::new()
        .name("emulation-session-mixed-loaded-gba-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(94);
            let bios_bytes = vec![0u8; 0x0000_4000];
            let multiboot_payload_bytes = 0xE3A0_0001u32.to_le_bytes();
            let session = GbaLinkedSession::from_optional_loaded_machines(
                session_id,
                vec![
                    Some(GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes)).unwrap()),
                    None,
                    Some(GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes)).unwrap()),
                ],
            )
            .unwrap();

            let topology_summary = session.topology_summary();
            let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
            let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
            let machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();

            assert_eq!(topology_summary.session_id(), session_id);
            assert_eq!(topology_summary.console_handles().len(), 3);
            assert_eq!(machine_0_state.multiplayer_device_id(), 0);
            assert_eq!(machine_0_state.connected_device_count(), 2);
            assert_eq!(machine_1_state.multiplayer_device_id(), 1);
            assert_eq!(machine_1_state.connected_device_count(), 2);
            assert_eq!(machine_2_state.multiplayer_device_id(), 2);
            assert_eq!(machine_2_state.connected_device_count(), 2);
            assert_eq!(session.machine_load_report(0).unwrap().unwrap().boot_path(), GbaMachineBootPath::Bios);
            assert!(
                session
                    .machine_load_report(0)
                    .unwrap()
                    .unwrap()
                    .firmware_metadata()
                    .is_some()
            );
            assert!(session.machine_load_report(1).unwrap().is_none());
            assert_eq!(session.machine_load_report(2).unwrap().unwrap().boot_path(), GbaMachineBootPath::Multiboot);
            assert!(
                session
                    .machine_load_report(2)
                    .unwrap()
                    .unwrap()
                    .cartridge_metadata()
                    .is_none()
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn session_step_advances_loaded_arm7tdmi_programs_during_normal_machine_stepping() {
    std::thread::Builder::new()
        .name("emulation-session-arm7-machine-step-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(100);
            let multiboot_payload_bytes = build_test_joybus_bootstrap_multiboot_payload();
            let mut session = GbaLinkedSession::from_optional_loaded_machines(
                session_id,
                vec![
                    None,
                    Some(GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_multiboot_ewram_payload_bytes(&multiboot_payload_bytes)).unwrap()),
                ],
            )
            .unwrap();

            let mut executed_instruction_count = 0u32;
            for _step_index in 0..128 {
                let step_outcome = session.step(1).unwrap();
                assert_eq!(step_outcome.machine_step_outcomes().len(), 2);
                assert_eq!(
                    step_outcome
                        .machine_step_outcome(0)
                        .unwrap()
                        .executed_arm7tdmi_instruction_count(),
                    0
                );
                executed_instruction_count += step_outcome
                    .machine_step_outcome(1)
                    .unwrap()
                    .executed_arm7tdmi_instruction_count();
                let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
                if machine_1_state.mode() == GbaSerialMode::JoyBus && machine_1_state.joybus_control() == 0x0040 && machine_1_state.joybus_status() == 0x0030 {
                    break;
                }
            }
            let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
            let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();

            assert!(executed_instruction_count > 0);
            assert_eq!(machine_0_state.mode(), GbaSerialMode::Gpio);
            assert_eq!(machine_1_state.mode(), GbaSerialMode::JoyBus);
            assert_eq!(machine_1_state.joybus_control(), 0x0040);
            assert_eq!(machine_1_state.joybus_status(), 0x0030);
            assert!(
                session
                    .pending_joybus_host_command_requests()
                    .unwrap()
                    .is_empty()
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn set_pressed_keys_routes_to_the_requested_console_only() {
    let session_id = SessionId(96);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .machine_mut(1)
        .unwrap()
        .write_key_control(0x4000 | 0x0001)
        .unwrap();

    assert!(!session.set_pressed_keys(0, 0x0001).unwrap());
    assert!(session.set_pressed_keys(1, 0x0001).unwrap());
}

#[test]
fn step_clears_multiplayer_readiness_when_attached_modes_diverge() {
    let session_id = SessionId(24);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_mode_control(0x0000)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_control(0x2000)
        .unwrap();

    let step_outcome = session.step(0).unwrap();
    let multiplayer_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let gpio_state = session.machine(1).unwrap().serial_port_state().unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 2);
    assert_eq!(multiplayer_state.mode(), GbaSerialMode::Multiplayer);
    assert!(!multiplayer_state.multiplayer_ready());
    assert_eq!(gpio_state.mode(), GbaSerialMode::Gpio);
}

#[test]
fn step_restores_multiplayer_readiness_when_all_attached_machines_match() {
    let session_id = SessionId(25);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_mode_control(0x0000)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_control(0x2000)
        .unwrap();
    session
        .machine_mut(1)
        .unwrap()
        .write_serial_mode_control(0x0000)
        .unwrap();
    session
        .machine_mut(1)
        .unwrap()
        .write_serial_control(0x2000)
        .unwrap();

    session.step(0).unwrap();
    let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();

    assert_eq!(machine_0_state.mode(), GbaSerialMode::Multiplayer);
    assert!(machine_0_state.multiplayer_ready());
    assert_eq!(machine_1_state.mode(), GbaSerialMode::Multiplayer);
    assert!(machine_1_state.multiplayer_ready());
}

#[test]
fn step_surfaces_completed_frame_events_for_attached_gbas() {
    let session_id = SessionId(46);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    let step_outcome = session.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160).unwrap();

    assert_eq!(
        step_outcome.completed_frame_events(),
        &[
            GbaLinkedSessionCompletedFrameEvent::new(ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance), 1, FrameIndex(0),),
            GbaLinkedSessionCompletedFrameEvent::new(ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance), 1, FrameIndex(0),),
        ]
    );
    assert_eq!(step_outcome.completed_frame_publications().len(), 2);
    assert_eq!(
        step_outcome.completed_frame_publications()[0].console_handle(),
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(step_outcome.completed_frame_publications()[0].completed_frame_handoff_count(), 1);
    assert_eq!(
        step_outcome.completed_frame_publications()[0]
            .completed_frame()
            .frame_index(),
        FrameIndex(0)
    );
    assert_eq!(
        step_outcome.completed_frame_publications()[0]
            .completed_frame()
            .visible_frame()
            .captured_scanline_count(),
        160
    );
    assert_eq!(
        step_outcome.completed_frame_publications()[0].completed_frame(),
        session.machine(0).unwrap().completed_frame().unwrap()
    );
    assert_eq!(
        step_outcome.completed_frame_publications()[1].console_handle(),
        ConsoleHandle::new(session_id, 1, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(step_outcome.completed_frame_publications()[1].completed_frame_handoff_count(), 1);
    assert_eq!(
        step_outcome.completed_frame_publications()[1]
            .completed_frame()
            .frame_index(),
        FrameIndex(0)
    );
    assert_eq!(
        step_outcome.completed_frame_publications()[1]
            .completed_frame()
            .visible_frame()
            .captured_scanline_count(),
        160
    );
    assert_eq!(
        step_outcome.completed_frame_publications()[1].completed_frame(),
        session.machine(1).unwrap().completed_frame().unwrap()
    );
}

#[test]
fn step_reports_latest_completed_frame_index_when_one_step_crosses_multiple_frames() {
    let session_id = SessionId(47);
    let mut session = GbaLinkedSession::new(session_id, 1).unwrap();

    let step_outcome = session
        .step(GBA_PPU_SCANLINE_CYCLE_COUNT * (160 + 68 + 160))
        .unwrap();

    assert_eq!(
        step_outcome.completed_frame_events(),
        &[GbaLinkedSessionCompletedFrameEvent::new(
            ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance),
            2,
            FrameIndex(1),
        )]
    );
    assert_eq!(
        step_outcome
            .machine_step_outcome(0)
            .unwrap()
            .completed_frame_handoff_count(),
        2
    );
    assert_eq!(step_outcome.completed_frame_publications().len(), 1);
    assert_eq!(
        step_outcome.completed_frame_publications()[0].console_handle(),
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(step_outcome.completed_frame_publications()[0].completed_frame_handoff_count(), 2);
    assert_eq!(
        step_outcome.completed_frame_publications()[0]
            .completed_frame()
            .frame_index(),
        FrameIndex(1)
    );
    assert_eq!(
        step_outcome.completed_frame_publications()[0]
            .completed_frame()
            .visible_frame()
            .captured_scanline_count(),
        160
    );
    assert_eq!(
        step_outcome.completed_frame_publications()[0].completed_frame(),
        session.machine(0).unwrap().completed_frame().unwrap()
    );
}

#[test]
fn step_coordinates_multiplayer_transfers_across_attached_machines() {
    let session_id = SessionId(26);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    configure_multiplayer_port(session.machine_mut(2).unwrap(), 0x3333, 0x2002);

    let total_cycle_count = match session
        .machine(0)
        .unwrap()
        .active_serial_transfer()
        .unwrap()
        .unwrap()
    {
        GbaSerialTransferRequest::Multiplayer { total_cycle_count, .. } => total_cycle_count,
        GbaSerialTransferRequest::Normal8 { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
            panic!("expected an active multiplayer transfer")
        }
    };
    let step_outcome = session.step(total_cycle_count).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 3);
    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .propagated_master_transfer_start()
    );
    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer()
    );
    assert_eq!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );
    assert!(
        !step_outcome
            .machine_step_outcome(0)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );
    assert!(
        !step_outcome
            .machine_step_outcome(1)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );
    assert!(
        !step_outcome
            .machine_step_outcome(2)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );

    let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let machine_2_state = session.machine(2).unwrap().serial_port_state().unwrap();

    assert_eq!(machine_0_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(machine_1_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(machine_2_state.multiplayer_receive_data(), [0x1111, 0x2222, 0x3333, 0xFFFF]);
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_advances_multiplayer_transfers_without_completing_them_until_every_machine_is_ready() {
    let session_id = SessionId(31);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    configure_multiplayer_port(session.machine_mut(2).unwrap(), 0x3333, 0x2002);

    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let step_outcome = session.step(1).unwrap();

    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .propagated_master_transfer_start()
    );
    assert!(
        !step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer()
    );
    assert_eq!(active_multiplayer_remaining_cycle_count(session.machine(0).unwrap()), total_cycle_count - 1);
    assert_eq!(active_multiplayer_remaining_cycle_count(session.machine(1).unwrap()), total_cycle_count - 1);
    assert_eq!(active_multiplayer_remaining_cycle_count(session.machine(2).unwrap()), total_cycle_count - 1);
}

#[test]
fn step_surfaces_post_completion_cycle_counts_for_linked_multiplayer_transfers() {
    let session_id = SessionId(102);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2083);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2003);

    let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
    let step_outcome = session.step(total_cycle_count + 3).unwrap();

    assert!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer()
    );
    assert_eq!(
        step_outcome
            .multiplayer_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(3)
    );
}

#[test]
fn step_consumes_post_completion_cycles_for_linked_multiplayer_serial_irqs() {
    std::thread::Builder::new()
        .name("emulation-session-multiplayer-serial-irq-timing-test".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let session_id = SessionId(103);
            let bios_bytes = build_serial_irq_timing_test_bios();
            let mut session = GbaLinkedSession::from_loaded_machines(
                session_id,
                vec![
                    GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes)).unwrap(),
                    GbaProgramLoader::load_machine(GbaProgramLoadRequest::new().with_bios_bytes(&bios_bytes)).unwrap(),
                ],
            )
            .unwrap();

            session.step(64).unwrap();
            assert_eq!(
                session
                    .machine(0)
                    .unwrap()
                    .arm7tdmi_register_file()
                    .read_register(7)
                    .unwrap(),
                0
            );
            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .arm7tdmi_register_file()
                    .read_register(7)
                    .unwrap(),
                0
            );

            configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x6083);
            configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x6003);

            let total_cycle_count = active_multiplayer_cycle_count(session.machine(0).unwrap());
            let transfer_step_outcome = session.step(total_cycle_count + 3).unwrap();

            assert!(
                transfer_step_outcome
                    .multiplayer_link_step_outcome()
                    .completed_transfer()
            );
            assert_eq!(
                transfer_step_outcome
                    .multiplayer_link_step_outcome()
                    .completed_transfer_post_event_cycle_count(),
                Some(3)
            );
            assert_eq!(
                session
                    .machine(0)
                    .unwrap()
                    .arm7tdmi_register_file()
                    .read_register(7)
                    .unwrap(),
                0
            );
            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .arm7tdmi_register_file()
                    .read_register(7)
                    .unwrap(),
                0
            );

            session.step(5).unwrap();

            assert_eq!(
                session
                    .machine(0)
                    .unwrap()
                    .arm7tdmi_register_file()
                    .read_register(7)
                    .unwrap(),
                0x77
            );
            assert_eq!(
                session
                    .machine(1)
                    .unwrap()
                    .arm7tdmi_register_file()
                    .read_register(7)
                    .unwrap(),
                0x77
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn step_rejects_multiplayer_transfers_when_attached_topology_drifted() {
    let session_id = SessionId(32);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    session
        .machine_mut(1)
        .unwrap()
        .set_serial_connected_device_count(0)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session expected connected device count 1 for 2 attached machines before propagating a multiplayer transfer start, but machine 1 reported 0"
    );
}

#[test]
fn step_coordinates_normal_8_transfers_across_attached_machines() {
    let session_id = SessionId(27);
    let mut session = GbaLinkedSession::new(session_id, 3).unwrap();

    configure_normal_8_primary_port(session.machine_mut(0).unwrap(), 0x11, 0x4082);
    configure_normal_8_secondary_port(session.machine_mut(1).unwrap(), 0x22, 0x4000);
    configure_normal_8_secondary_port(session.machine_mut(2).unwrap(), 0x33, 0x4000);

    let step_outcome = session.step(64).unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 3);
    assert!(
        step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(step_outcome.normal_link_step_outcome().completed_transfer());
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_mode(),
        Some(GbaSerialMode::Normal8)
    );
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );
    assert!(
        step_outcome
            .machine_step_outcome(0)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );
    assert!(
        step_outcome
            .machine_step_outcome(1)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );
    assert!(
        step_outcome
            .machine_step_outcome(2)
            .unwrap()
            .serial_step_outcome()
            .advanced_transfer()
    );

    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0xFF
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0x11
    );
    assert_eq!(
        session
            .machine(2)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_8_data(),
        0x22
    );
    assert_eq!(session.machine(0).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(1).unwrap().active_serial_transfer().unwrap(), None);
    assert_eq!(session.machine(2).unwrap().active_serial_transfer().unwrap(), None);
}

#[test]
fn step_coordinates_normal_32_transfers_across_attached_machines() {
    let session_id = SessionId(28);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_primary_port(session.machine_mut(0).unwrap(), 0x1122_3344, 0x5082);
    configure_normal_32_secondary_port(session.machine_mut(1).unwrap(), 0x5566_7788, 0x5000);

    let step_outcome = session.step(256).unwrap();

    assert!(
        step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    );
    assert!(step_outcome.normal_link_step_outcome().completed_transfer());
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_mode(),
        Some(GbaSerialMode::Normal32)
    );
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(0)
    );
    assert_eq!(
        session
            .machine(0)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0xFFFF_FFFF
    );
    assert_eq!(
        session
            .machine(1)
            .unwrap()
            .serial_port_state()
            .unwrap()
            .normal_32_data(),
        0x1122_3344
    );
}

#[test]
fn step_surfaces_post_completion_cycle_counts_for_linked_normal_32_transfers() {
    let session_id = SessionId(101);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_primary_port(session.machine_mut(0).unwrap(), 0x1122_3344, 0x5082);
    configure_normal_32_secondary_port(session.machine_mut(1).unwrap(), 0x5566_7788, 0x5000);

    let step_outcome = session.step(259).unwrap();

    assert!(step_outcome.normal_link_step_outcome().completed_transfer());
    assert_eq!(
        step_outcome
            .normal_link_step_outcome()
            .completed_transfer_post_event_cycle_count(),
        Some(3)
    );
    assert_eq!(
        step_outcome
            .machine_step_outcome(0)
            .unwrap()
            .serial_step_outcome()
            .transfer_ready_post_event_cycle_count(),
        Some(3)
    );
    assert_eq!(
        step_outcome
            .machine_step_outcome(1)
            .unwrap()
            .serial_step_outcome()
            .transfer_ready_post_event_cycle_count(),
        Some(3)
    );
}

#[test]
fn step_rejects_normal_transfer_mode_mismatches_before_machine_state_advances() {
    let session_id = SessionId(29);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_32_primary_port(session.machine_mut(0).unwrap(), 0x1122_3344, 0x5082);
    configure_normal_8_secondary_port(session.machine_mut(1).unwrap(), 0x55, 0x4000);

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

    configure_normal_8_secondary_port(session.machine_mut(0).unwrap(), 0x11, 0x4000);
    configure_normal_8_primary_port(session.machine_mut(1).unwrap(), 0x22, 0x4082);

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
fn step_rejects_mode_switches_while_a_linked_multiplayer_transfer_is_in_progress() {
    let session_id = SessionId(33);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_multiplayer_port(session.machine_mut(0).unwrap(), 0x1111, 0x2082);
    configure_multiplayer_port(session.machine_mut(1).unwrap(), 0x2222, 0x2002);
    session.step(1).unwrap();

    session
        .machine_mut(1)
        .unwrap()
        .write_serial_mode_control(0xC000)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed machine 1 switch serial mode from Multiplayer to JoyBus while a linked Multiplayer transfer was in progress"
    );
}

#[test]
fn step_rejects_cleared_linked_transfers_before_the_session_owner_completes_them() {
    let session_id = SessionId(34);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    configure_normal_8_primary_port(session.machine_mut(0).unwrap(), 0x11, 0x4082);
    configure_normal_8_secondary_port(session.machine_mut(1).unwrap(), 0x22, 0x4000);
    session.step(1).unwrap();

    session
        .machine_mut(1)
        .unwrap()
        .write_serial_control(0x4000)
        .unwrap();

    let step_error = session.step(0).unwrap_err();

    assert_eq!(
        step_error.message(),
        "gba linked session observed only 1 of 2 attached machines still reporting an in-flight Normal8 transfer before the session owner completed it"
    );
}

#[test]
fn step_surfaces_pending_joybus_host_commands_without_advancing_machine_state() {
    let session_id = SessionId(35);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_mode_control(0xC000)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_joybus_transmit_data(0x1122_3344)
        .unwrap();

    let pending_requests = session.pending_joybus_host_command_requests().unwrap();
    let step_outcome = session.step(0).unwrap();
    let joybus_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(pending_requests.len(), 1);
    assert_eq!(
        pending_requests[0].console_handle(),
        ConsoleHandle::new(session_id, 0, ConsoleKind::GameBoyAdvance)
    );
    assert_eq!(pending_requests[0].console_index(), 0);
    assert_eq!(pending_requests[0].game_boy_player_joybus_command(), GbaGameBoyPlayerJoybusCommand::Transfer);
    assert!(step_outcome.blocked_on_joybus_host_work());
    assert_eq!(step_outcome.machine_step_outcomes().len(), 0);
    assert_eq!(step_outcome.pending_joybus_host_command_requests(), pending_requests.as_slice());
    assert!(step_outcome.completed_frame_events().is_empty());
    assert!(step_outcome.completed_frame_publications().is_empty());
    assert_eq!(joybus_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(joybus_state.joybus_transmit_data(), 0x1122_3344);
    assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(joybus_state.joybus_activity_pending());
    assert_eq!(joybus_state.unsupported_activity(), Some(GbaSerialUnsupportedActivity::JoyBus));
}

#[test]
fn session_can_execute_direct_game_boy_player_joybus_command_packets_against_a_target_console() {
    let session_id = SessionId(99);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .machine_mut(1)
        .unwrap()
        .write_serial_mode_control(0xC000)
        .unwrap();
    session
        .machine_mut(1)
        .unwrap()
        .write_serial_joybus_control(0x0040)
        .unwrap();

    let (encoded_command, command_len) = GbaGameBoyPlayerJoybusCommand::Receive { received_data: 0x1122_3344 }.encode();
    let (encoded_response, response_len) = session
        .execute_game_boy_player_joybus_command_packet(1, &encoded_command[..command_len])
        .unwrap();
    let machine_0_state = session.machine(0).unwrap().serial_port_state().unwrap();
    let machine_1_state = session.machine(1).unwrap().serial_port_state().unwrap();
    let step_outcome = session.step(0).unwrap();

    assert_eq!(&encoded_response[..response_len], &[0x02]);
    assert_eq!(machine_0_state.mode(), GbaSerialMode::Gpio);
    assert_eq!(machine_1_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(machine_1_state.joybus_control(), 0x0042);
    assert_eq!(machine_1_state.joybus_status(), 0x0002);
    assert_eq!(machine_1_state.joybus_receive_data(), 0x1122_3344);
    assert!(!step_outcome.blocked_on_joybus_host_work());
    assert!(step_outcome.pending_joybus_host_command_requests().is_empty());
    assert_eq!(step_outcome.machine_step_outcomes().len(), 2);
}

#[test]
fn session_can_execute_pending_game_boy_player_joybus_commands_and_then_step_normally() {
    let session_id = SessionId(39);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_mode_control(0xC000)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_joybus_control(0x0040)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_joybus_status(0x0030)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_joybus_transmit_data(0x1122_3344)
        .unwrap();

    let request = session.pending_joybus_host_command_requests().unwrap()[0];
    let response = session
        .execute_pending_game_boy_player_joybus_command(request, request.game_boy_player_joybus_command())
        .unwrap();
    let step_outcome = session.step(0).unwrap();
    let joybus_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(
        response,
        GbaGameBoyPlayerJoybusResponse::TransferData {
            transmit_data: 0x1122_3344,
            status: 0x38,
        }
    );
    assert!(!step_outcome.blocked_on_joybus_host_work());
    assert!(step_outcome.pending_joybus_host_command_requests().is_empty());
    assert_eq!(step_outcome.machine_step_outcomes().len(), 2);
    assert_eq!(joybus_state.joybus_control(), 0x0044);
    assert_eq!(joybus_state.joybus_status(), 0x0030);
    assert_eq!(joybus_state.pending_joybus_host_command(), None);
    assert_eq!(session.pending_joybus_host_command_requests().unwrap(), Vec::new());
}

#[test]
fn session_can_execute_pending_game_boy_player_joybus_command_packets_and_then_step_normally() {
    let session_id = SessionId(43);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_mode_control(0xC000)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_joybus_control(0x0040)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_joybus_status(0x0030)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_joybus_transmit_data(0x1122_3344)
        .unwrap();

    let request = session.pending_joybus_host_command_requests().unwrap()[0];
    let (encoded_command, command_len) = request.game_boy_player_joybus_command().encode();
    let (encoded_response, response_len) = session
        .execute_pending_game_boy_player_joybus_command_packet(request, &encoded_command[..command_len])
        .unwrap();
    let step_outcome = session.step(0).unwrap();

    assert_eq!(&encoded_response[..response_len], &[0x44, 0x33, 0x22, 0x11, 0x38]);
    assert!(!step_outcome.blocked_on_joybus_host_work());
    assert!(step_outcome.pending_joybus_host_command_requests().is_empty());
    assert_eq!(step_outcome.machine_step_outcomes().len(), 2);
}

#[test]
fn session_rejects_mismatched_pending_game_boy_player_joybus_packets_without_consuming_host_work() {
    let session_id = SessionId(44);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_mode_control(0xC000)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_joybus_transmit_data(0x1122_3344)
        .unwrap();

    let request = session.pending_joybus_host_command_requests().unwrap()[0];
    let packet_error = session
        .execute_pending_game_boy_player_joybus_command_packet(request, &[0x00])
        .unwrap_err();
    let joybus_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(
        packet_error.message(),
        "gba linked session expected pending Game Boy Player JoyBus command Transfer for console 0, but received Poll"
    );
    assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(joybus_state.joybus_activity_pending());
    assert_eq!(session.pending_joybus_host_command_requests().unwrap().len(), 1);
}

#[test]
fn session_rejects_stale_pending_game_boy_player_joybus_requests_after_host_work_is_serviced() {
    let session_id = SessionId(45);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_mode_control(0xC000)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_joybus_transmit_data(0x1122_3344)
        .unwrap();

    let request = session.pending_joybus_host_command_requests().unwrap()[0];
    let (encoded_command, command_len) = request.game_boy_player_joybus_command().encode();

    session
        .execute_pending_game_boy_player_joybus_command(request, request.game_boy_player_joybus_command())
        .unwrap();

    let request_error = session
        .execute_pending_game_boy_player_joybus_command_packet(request, &encoded_command[..command_len])
        .unwrap_err();

    assert_eq!(
        request_error.message(),
        "gba linked session no longer has a pending JoyBus host command for console 0 while servicing Transfer"
    );
    assert!(
        session
            .pending_joybus_host_command_requests()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn session_rejects_invalid_pending_game_boy_player_joybus_command_packets_without_consuming_pending_host_work() {
    let session_id = SessionId(42);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_mode_control(0xC000)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_joybus_transmit_data(0x1122_3344)
        .unwrap();

    let request = session.pending_joybus_host_command_requests().unwrap()[0];
    let packet_error = session
        .execute_pending_game_boy_player_joybus_command_packet(request, &[0x15, 0x44])
        .unwrap_err();
    let joybus_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(
        packet_error.message(),
        "game boy player receive packets must contain 5 bytes, but 2 were provided"
    );
    assert_eq!(joybus_state.pending_joybus_host_command(), Some(GbaSerialJoybusCommand::Transfer));
    assert!(joybus_state.joybus_activity_pending());
    assert_eq!(session.pending_joybus_host_command_requests().unwrap().len(), 1);
}

#[test]
fn step_allows_handled_joybus_commands_once_no_host_command_is_pending() {
    let session_id = SessionId(38);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_mode_control(0xC000)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_joybus_control(0x0040)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .execute_serial_joybus_command(GbaSerialJoybusCommand::Receive { received_data: 0x1122_3344 })
        .unwrap();

    let step_outcome = session.step(0).unwrap();
    let joybus_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(step_outcome.machine_step_outcomes().len(), 2);
    assert_eq!(joybus_state.mode(), GbaSerialMode::JoyBus);
    assert_eq!(joybus_state.joybus_control(), 0x0042);
    assert_eq!(joybus_state.joybus_status(), 0x0002);
    assert_eq!(joybus_state.joybus_receive_data(), 0x1122_3344);
    assert_eq!(joybus_state.pending_joybus_host_command(), None);
    assert!(!joybus_state.joybus_activity_pending());
    assert_eq!(joybus_state.unsupported_activity(), None);
}

#[test]
fn step_rejects_unsupported_uart_activity_before_machine_state_advances() {
    let session_id = SessionId(36);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_mode_control(0x0000)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_control(0x3000)
        .unwrap();
    session
        .machine_mut(0)
        .unwrap()
        .write_serial_normal_8_data(0x7A)
        .unwrap();

    let step_error = session.step(0).unwrap_err();
    let uart_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot coordinate unsupported Uart serial activity on machine 0"
    );
    assert_eq!(uart_state.mode(), GbaSerialMode::Uart);
    assert_eq!(uart_state.normal_8_data(), 0x7A);
    assert!(uart_state.uart_activity_pending());
    assert_eq!(uart_state.unsupported_activity(), Some(GbaSerialUnsupportedActivity::Uart));
}

#[test]
fn step_rejects_unsupported_gpio_activity_before_machine_state_advances() {
    let session_id = SessionId(37);
    let mut session = GbaLinkedSession::new(session_id, 2).unwrap();

    session
        .machine_mut(0)
        .unwrap()
        .write_serial_mode_control(0x81FF)
        .unwrap();

    let step_error = session.step(0).unwrap_err();
    let gpio_state = session.machine(0).unwrap().serial_port_state().unwrap();

    assert_eq!(
        step_error.message(),
        "gba linked session cannot coordinate unsupported Gpio serial activity on machine 0"
    );
    assert_eq!(gpio_state.mode(), GbaSerialMode::Gpio);
    assert!(gpio_state.gpio_activity_pending());
    assert_eq!(gpio_state.unsupported_activity(), Some(GbaSerialUnsupportedActivity::Gpio));
}

fn configure_multiplayer_port(
    machine: &mut emulation_gba_machine::GbaMachine,
    send_data: u16,
    serial_control_value: u16,
) {
    machine.write_serial_mode_control(0x0000).unwrap();
    machine.write_serial_multiplayer_send_data(send_data).unwrap();
    machine.write_serial_control(serial_control_value).unwrap();
}

fn configure_normal_8_primary_port(
    machine: &mut emulation_gba_machine::GbaMachine,
    send_data: u8,
    serial_control_value: u16,
) {
    machine.write_serial_mode_control(0x0000).unwrap();
    machine.write_serial_normal_8_data(send_data).unwrap();
    machine.write_serial_control(serial_control_value).unwrap();
}

fn configure_normal_8_secondary_port(
    machine: &mut emulation_gba_machine::GbaMachine,
    send_data: u8,
    serial_control_value: u16,
) {
    machine.write_serial_mode_control(0x0000).unwrap();
    machine.write_serial_normal_8_data(send_data).unwrap();
    machine.write_serial_control(serial_control_value).unwrap();
}

fn configure_normal_32_primary_port(
    machine: &mut emulation_gba_machine::GbaMachine,
    send_data: u32,
    serial_control_value: u16,
) {
    machine.write_serial_mode_control(0x0000).unwrap();
    machine.write_serial_normal_32_data(send_data).unwrap();
    machine.write_serial_control(serial_control_value).unwrap();
}

fn configure_normal_32_secondary_port(
    machine: &mut emulation_gba_machine::GbaMachine,
    send_data: u32,
    serial_control_value: u16,
) {
    machine.write_serial_mode_control(0x0000).unwrap();
    machine.write_serial_normal_32_data(send_data).unwrap();
    machine.write_serial_control(serial_control_value).unwrap();
}

fn active_multiplayer_cycle_count(machine: &emulation_gba_machine::GbaMachine) -> u32 {
    match machine.active_serial_transfer().unwrap().unwrap() {
        GbaSerialTransferRequest::Multiplayer { total_cycle_count, .. } => total_cycle_count,
        GbaSerialTransferRequest::Normal8 { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
            panic!("expected an active multiplayer transfer")
        }
    }
}

fn active_multiplayer_remaining_cycle_count(machine: &emulation_gba_machine::GbaMachine) -> u32 {
    match machine.active_serial_transfer().unwrap().unwrap() {
        GbaSerialTransferRequest::Multiplayer { remaining_cycle_count, .. } => remaining_cycle_count,
        GbaSerialTransferRequest::Normal8 { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
            panic!("expected an active multiplayer transfer")
        }
    }
}

fn build_serial_irq_timing_test_bios() -> Vec<u8> {
    const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;

    let serial_interrupt_enable_mask = 0x0080u32;
    let enable_serial_interrupt_opcode = 0xE3A0_1000 | serial_interrupt_enable_mask;
    let mut bios_bytes = vec![0u8; GBA_BIOS_BYTE_COUNT];
    let instruction_words = [
        0xEA00_0007u32,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE3A0_7077,
        0xEAFF_FFFE,
        0xE1A0_0000,
        0xE59F_0014,
        enable_serial_interrupt_opcode,
        0xE580_1000,
        0xE59F_0010,
        0xE3A0_1001,
        0xE580_1000,
        0xEAFF_FFFE,
        0x0400_0200,
        0x0000_0000,
        0x0400_0208,
    ];

    for (instruction_index, instruction_word) in instruction_words.into_iter().enumerate() {
        let instruction_address = instruction_index * std::mem::size_of::<u32>();
        bios_bytes[instruction_address..instruction_address + std::mem::size_of::<u32>()].copy_from_slice(&instruction_word.to_le_bytes());
    }

    bios_bytes
}

fn build_test_joybus_bootstrap_multiboot_payload() -> Vec<u8> {
    [
        0xE3A0_0301u32,
        0xE280_0C01,
        0xE3A0_1903,
        0xE1C0_13B4,
        0xE3A0_1040,
        0xE1C0_14B0,
        0xE3A0_1030,
        0xE1C0_15B8,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect()
}
