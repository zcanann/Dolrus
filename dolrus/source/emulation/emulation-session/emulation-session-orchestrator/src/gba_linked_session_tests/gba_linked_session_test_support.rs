pub(super) use common_types::FrameIndex;
pub(super) use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse, GbaGameBoyPlayerPendingJoybusHostCommand};
pub(super) use emulation_gba_loader::GbaProgramLoadRequest;
pub(super) use emulation_gba_machine::{GbaMachine, GbaMachineBootPath};
pub(super) use emulation_gba_serial::{GbaSerialJoybusCommand, GbaSerialMode, GbaSerialTransferRequest, GbaSerialUnsupportedActivity};
pub(super) use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId};

pub(super) use crate::{
    GbaLinkedSession, GbaLinkedSessionCompletedFrameEvent, GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
    GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand, GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionServicedJoybusHostCommand,
    GbaLinkedSessionStepOutcome,
};

pub(super) const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;
pub(super) const TEST_OFFICIAL_GBA_BIOS_CHECKSUM: u32 = 0xBAAE_187F;
pub(super) const TEST_GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;

pub(super) fn configure_multiplayer_port(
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

pub(super) fn configure_normal_8_port(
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

pub(super) fn configure_normal_32_port(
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

pub(super) fn configure_pending_game_boy_player_joybus_transfer(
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

pub(super) fn build_three_machine_prepared_multiplayer_start_session(session_id: SessionId) -> GbaLinkedSession {
    build_prepared_multiplayer_start_session(session_id, &[(0x1111, 0x2082), (0x2222, 0x2002), (0x3333, 0x2002)])
}

pub(super) fn build_three_machine_active_multiplayer_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_three_machine_prepared_multiplayer_start_session(session_id);

    session.activate_secondary_multiplayer_transfer(1).unwrap();
    session.activate_secondary_multiplayer_transfer(2).unwrap();

    session
}

pub(super) fn build_four_machine_prepared_multiplayer_start_session(session_id: SessionId) -> GbaLinkedSession {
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

pub(super) fn build_four_machine_active_multiplayer_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_four_machine_prepared_multiplayer_start_session(session_id);

    session.activate_secondary_multiplayer_transfer(1).unwrap();
    session.activate_secondary_multiplayer_transfer(2).unwrap();
    session.activate_secondary_multiplayer_transfer(3).unwrap();

    session
}

pub(super) fn build_two_machine_ready_multiplayer_completion_session(session_id: SessionId) -> GbaLinkedSession {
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

pub(super) fn build_three_machine_ready_multiplayer_completion_session(session_id: SessionId) -> GbaLinkedSession {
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

pub(super) fn build_three_machine_prepared_normal_8_start_session(session_id: SessionId) -> GbaLinkedSession {
    build_prepared_normal_8_start_session(session_id, &[(0x11, 0x4082), (0x22, 0x4000), (0x33, 0x4000)])
}

pub(super) fn build_three_machine_active_normal_8_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_three_machine_prepared_normal_8_start_session(session_id);

    session.activate_secondary_normal_transfer(1, 64).unwrap();
    session.activate_secondary_normal_transfer(2, 64).unwrap();

    session
}

pub(super) fn build_four_machine_prepared_normal_8_start_session(session_id: SessionId) -> GbaLinkedSession {
    build_prepared_normal_8_start_session(session_id, &[(0x11, 0x4082), (0x22, 0x4000), (0x33, 0x4000), (0x44, 0x4000)])
}

pub(super) fn build_four_machine_active_normal_8_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_four_machine_prepared_normal_8_start_session(session_id);

    session.activate_secondary_normal_transfer(1, 64).unwrap();
    session.activate_secondary_normal_transfer(2, 64).unwrap();
    session.activate_secondary_normal_transfer(3, 64).unwrap();

    session
}

pub(super) fn build_three_machine_prepared_normal_32_start_session(session_id: SessionId) -> GbaLinkedSession {
    build_prepared_normal_32_start_session(
        session_id,
        &[
            (0x1122_3344, 0x5082),
            (0x5566_7788, 0x5000),
            (0x99AA_BBCC, 0x5000),
        ],
    )
}

pub(super) fn build_three_machine_active_normal_32_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_three_machine_prepared_normal_32_start_session(session_id);

    session.activate_secondary_normal_transfer(1, 256).unwrap();
    session.activate_secondary_normal_transfer(2, 256).unwrap();

    session
}

pub(super) fn build_four_machine_prepared_normal_32_start_session(session_id: SessionId) -> GbaLinkedSession {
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

pub(super) fn build_four_machine_active_normal_32_start_session(session_id: SessionId) -> GbaLinkedSession {
    let mut session = build_four_machine_prepared_normal_32_start_session(session_id);

    session.activate_secondary_normal_transfer(1, 256).unwrap();
    session.activate_secondary_normal_transfer(2, 256).unwrap();
    session.activate_secondary_normal_transfer(3, 256).unwrap();

    session
}

pub(super) fn build_three_machine_normal_8_inflight_session(session_id: SessionId) -> GbaLinkedSession {
    build_normal_8_inflight_session(session_id, &[(0x11, 0x4082), (0x22, 0x4000), (0x33, 0x4000)])
}

pub(super) fn build_four_machine_normal_8_inflight_session(session_id: SessionId) -> GbaLinkedSession {
    build_normal_8_inflight_session(session_id, &[(0x11, 0x4082), (0x22, 0x4000), (0x33, 0x4000), (0x44, 0x4000)])
}

pub(super) fn build_three_machine_normal_32_inflight_session(session_id: SessionId) -> GbaLinkedSession {
    build_normal_32_inflight_session(
        session_id,
        &[
            (0x1122_3344, 0x5082),
            (0x5566_7788, 0x5000),
            (0x99AA_BBCC, 0x5000),
        ],
    )
}

pub(super) fn build_four_machine_normal_32_inflight_session(session_id: SessionId) -> GbaLinkedSession {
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

pub(super) fn build_three_machine_normal_8_session_after_zero_cycle_propagation(session_id: SessionId) -> GbaLinkedSession {
    build_normal_8_session_after_zero_cycle_propagation(session_id, &[(0x11, 0x4082), (0x22, 0x4000), (0x33, 0x4000)])
}

pub(super) fn build_four_machine_normal_8_session_after_zero_cycle_propagation(session_id: SessionId) -> GbaLinkedSession {
    build_normal_8_session_after_zero_cycle_propagation(session_id, &[(0x11, 0x4082), (0x22, 0x4000), (0x33, 0x4000), (0x44, 0x4000)])
}

pub(super) fn build_three_machine_normal_32_session_after_zero_cycle_propagation(session_id: SessionId) -> GbaLinkedSession {
    build_normal_32_session_after_zero_cycle_propagation(
        session_id,
        &[
            (0x1122_3344, 0x5082),
            (0x5566_7788, 0x5000),
            (0x99AA_BBCC, 0x5000),
        ],
    )
}

pub(super) fn build_four_machine_normal_32_session_after_zero_cycle_propagation(session_id: SessionId) -> GbaLinkedSession {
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

pub(super) fn active_multiplayer_cycle_count(machine: &GbaMachine) -> u32 {
    match machine.active_serial_transfer().unwrap().unwrap() {
        GbaSerialTransferRequest::Multiplayer { total_cycle_count, .. } => total_cycle_count,
        GbaSerialTransferRequest::Normal8 { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
            panic!("expected an active multiplayer transfer")
        }
    }
}

pub(super) fn active_multiplayer_remaining_cycle_count(machine: &GbaMachine) -> u32 {
    match machine.active_serial_transfer().unwrap().unwrap() {
        GbaSerialTransferRequest::Multiplayer { remaining_cycle_count, .. } => remaining_cycle_count,
        GbaSerialTransferRequest::Normal8 { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
            panic!("expected an active multiplayer transfer")
        }
    }
}

pub(super) fn active_normal_cycle_count(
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

pub(super) fn active_normal_remaining_cycle_count(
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

pub(super) fn build_serial_irq_timing_test_bios() -> Vec<u8> {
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

pub(super) fn build_guest_started_serial_irq_timing_test_bios(serial_control_value: u16) -> Vec<u8> {
    const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
    const GBA_IO_REGISTER_IE_ADDRESS: u32 = 0x0400_0200;
    const GBA_IO_REGISTER_IME_ADDRESS: u32 = 0x0400_0208;
    const GBA_SERIAL_CONTROL_ADDRESS: u32 = 0x0400_0128;
    const ARM_OPCODE_BRANCH_TO_SETUP: u32 = 0xEA00_0007;
    const ARM_OPCODE_BRANCH_TO_SELF: u32 = 0xEAFF_FFFE;

    let serial_interrupt_enable_mask = 0x0080u32;
    let enable_serial_interrupt_opcode = 0xE3A0_1000 | serial_interrupt_enable_mask;
    let bios_words = [
        ARM_OPCODE_BRANCH_TO_SETUP,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE1A0_0000,
        0xE3A0_7077,
        ARM_OPCODE_BRANCH_TO_SELF,
        0xE1A0_0000,
        arm_opcode_ldr_pc_relative(0, 32),
        enable_serial_interrupt_opcode,
        arm_opcode_str_r1_to_r0_plus_offset(0),
        arm_opcode_ldr_pc_relative(0, 28),
        0xE3A0_1001,
        arm_opcode_str_r1_to_r0_plus_offset(0),
        arm_opcode_ldr_pc_relative(0, 20),
        arm_opcode_ldr_pc_relative(1, 20),
        arm_opcode_strh_r1_to_r0_plus_offset(0),
        ARM_OPCODE_BRANCH_TO_SELF,
        GBA_IO_REGISTER_IE_ADDRESS,
        0x0000_0000,
        GBA_IO_REGISTER_IME_ADDRESS,
        GBA_SERIAL_CONTROL_ADDRESS,
        u32::from(serial_control_value),
    ];

    let mut bios_bytes = vec![0u8; GBA_BIOS_BYTE_COUNT];
    for (instruction_index, instruction_word) in bios_words.into_iter().enumerate() {
        let instruction_address = instruction_index * std::mem::size_of::<u32>();
        bios_bytes[instruction_address..instruction_address + std::mem::size_of::<u32>()].copy_from_slice(&instruction_word.to_le_bytes());
    }

    bios_bytes
}

pub(super) fn build_serial_control_write_test_bios(serial_control_value: u16) -> Vec<u8> {
    build_serial_halfword_write_test_bios(0x28, serial_control_value)
}

pub(super) fn build_serial_mode_control_write_test_bios(mode_control_value: u16) -> Vec<u8> {
    build_serial_halfword_write_test_bios(0x34, mode_control_value)
}

pub(super) fn build_serial_multiplayer_send_data_write_test_bios(send_data: u16) -> Vec<u8> {
    build_serial_halfword_write_test_bios(0x2A, send_data)
}

pub(super) fn build_serial_register_write_sequence_test_bios(serial_writes: &[(u16, u16)]) -> Vec<u8> {
    build_serial_halfword_write_sequence_test_bios(serial_writes)
}

pub(super) fn build_serial_normal_8_data_write_test_bios(send_data: u8) -> Vec<u8> {
    build_serial_halfword_write_test_bios(0x2A, u16::from(send_data))
}

pub(super) fn build_serial_normal_32_data_write_test_bios(send_data: u32) -> Vec<u8> {
    build_serial_word_write_test_bios(0x0020, send_data)
}

pub(super) fn build_branch_to_self_test_bios() -> Vec<u8> {
    const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
    const ARM_OPCODE_BRANCH_TO_SELF: u32 = 0xEAFF_FFFE;

    let mut bios_bytes = vec![0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[..std::mem::size_of::<u32>()].copy_from_slice(&ARM_OPCODE_BRANCH_TO_SELF.to_le_bytes());
    bios_bytes
}

pub(super) fn build_test_bios_with_official_checksum() -> Vec<u8> {
    let mut bios_bytes = vec![0u8; TEST_GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&TEST_OFFICIAL_GBA_BIOS_CHECKSUM.to_le_bytes());
    bios_bytes
}

pub(super) fn build_test_cartridge_rom(
    rom_byte_count: usize,
    game_title: &[u8; 12],
    game_code: &[u8; 4],
    save_signature: Option<(usize, &[u8])>,
) -> Vec<u8> {
    let mut rom_bytes = vec![0xFF; rom_byte_count];

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(game_title);
    rom_bytes[0x00AC..0x00B0].copy_from_slice(game_code);
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00B3] = 0x00;
    rom_bytes[0x00B4] = 0x00;
    rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
    rom_bytes[0x00BC] = 3;
    rom_bytes[0x00BD] = compute_test_cartridge_header_checksum(&rom_bytes);
    if let Some((signature_offset, signature_bytes)) = save_signature {
        rom_bytes[signature_offset..signature_offset + signature_bytes.len()].copy_from_slice(signature_bytes);
    }

    rom_bytes
}

fn build_serial_halfword_write_test_bios(
    serial_register_offset: u16,
    register_value: u16,
) -> Vec<u8> {
    build_serial_halfword_write_sequence_test_bios(&[(serial_register_offset, register_value)])
}

fn build_serial_word_write_test_bios(
    serial_register_offset: u16,
    register_value: u32,
) -> Vec<u8> {
    const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
    const GBA_SERIAL_CONTROL_WRITE_BASE_ADDRESS: u32 = 0x0400_0100;
    const ARM_OPCODE_BRANCH_TO_SELF: u32 = 0xEAFF_FFFE;
    let instruction_words = [
        arm_opcode_ldr_pc_relative(0, 8),
        arm_opcode_ldr_pc_relative(1, 8),
        arm_opcode_str_r1_to_r0_plus_offset(serial_register_offset),
        ARM_OPCODE_BRANCH_TO_SELF,
        GBA_SERIAL_CONTROL_WRITE_BASE_ADDRESS,
        register_value,
    ];

    let mut bios_bytes = vec![0u8; GBA_BIOS_BYTE_COUNT];
    for (instruction_index, instruction_word) in instruction_words.into_iter().enumerate() {
        let instruction_address = instruction_index * std::mem::size_of::<u32>();
        bios_bytes[instruction_address..instruction_address + std::mem::size_of::<u32>()].copy_from_slice(&instruction_word.to_le_bytes());
    }

    bios_bytes
}

fn build_serial_halfword_write_sequence_test_bios(serial_writes: &[(u16, u16)]) -> Vec<u8> {
    const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
    const GBA_SERIAL_CONTROL_WRITE_BASE_ADDRESS: u32 = 0x0400_0100;
    const ARM_OPCODE_BRANCH_TO_SELF: u32 = 0xEAFF_FFFE;
    let instruction_word_count = 1 + serial_writes.len() * 2 + 1;
    let literal_word_count = 1 + serial_writes.len();
    let mut bios_words = Vec::with_capacity(instruction_word_count + literal_word_count);

    bios_words.push(arm_opcode_ldr_pc_relative(0, instruction_word_count as u32 * 4 - 8));
    for (write_index, (serial_register_offset, _)) in serial_writes.iter().enumerate() {
        let literal_word_index = instruction_word_count + 1 + write_index;
        let ldr_instruction_index = 1 + write_index * 2;
        let literal_address = literal_word_index as u32 * 4;
        let pc_address = ldr_instruction_index as u32 * 4 + 8;

        bios_words.push(arm_opcode_ldr_pc_relative(1, literal_address - pc_address));
        bios_words.push(arm_opcode_strh_r1_to_r0_plus_offset(*serial_register_offset));
    }
    bios_words.push(ARM_OPCODE_BRANCH_TO_SELF);
    bios_words.push(GBA_SERIAL_CONTROL_WRITE_BASE_ADDRESS);
    for (_, register_value) in serial_writes {
        bios_words.push(u32::from(*register_value));
    }

    let mut bios_bytes = vec![0u8; GBA_BIOS_BYTE_COUNT];
    for (instruction_index, instruction_word) in bios_words.into_iter().enumerate() {
        let instruction_address = instruction_index * std::mem::size_of::<u32>();
        bios_bytes[instruction_address..instruction_address + std::mem::size_of::<u32>()].copy_from_slice(&instruction_word.to_le_bytes());
    }

    bios_bytes
}

fn compute_test_cartridge_header_checksum(rom_bytes: &[u8]) -> u8 {
    let header_sum = rom_bytes[0x00A0..=0x00BC]
        .iter()
        .fold(0u8, |running_sum, byte_value| running_sum.wrapping_add(*byte_value));

    0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
}

pub(super) fn build_test_joybus_bootstrap_multiboot_payload() -> Vec<u8> {
    build_multiboot_serial_write_payload(&[
        TestMultibootSerialWrite::Halfword {
            register_offset: 0x0034,
            value: 0xC000,
        },
        TestMultibootSerialWrite::Halfword {
            register_offset: 0x0040,
            value: 0x0040,
        },
        TestMultibootSerialWrite::Halfword {
            register_offset: 0x0058,
            value: 0x0030,
        },
    ])
}

pub(super) fn build_test_pending_joybus_host_transfer_multiboot_payload(joybus_transmit_data: u32) -> Vec<u8> {
    build_multiboot_serial_write_payload(&[
        TestMultibootSerialWrite::Halfword {
            register_offset: 0x0034,
            value: 0xC000,
        },
        TestMultibootSerialWrite::Halfword {
            register_offset: 0x0040,
            value: 0x0040,
        },
        TestMultibootSerialWrite::Halfword {
            register_offset: 0x0058,
            value: 0x0030,
        },
        TestMultibootSerialWrite::Word {
            register_offset: 0x0054,
            value: joybus_transmit_data,
        },
    ])
}

enum TestMultibootSerialWrite {
    Halfword { register_offset: u16, value: u16 },
    Word { register_offset: u16, value: u32 },
}

fn build_multiboot_serial_write_payload(serial_writes: &[TestMultibootSerialWrite]) -> Vec<u8> {
    const ARM_OPCODE_BRANCH_TO_SELF: u32 = 0xEAFF_FFFE;
    const GBA_SERIAL_CONTROL_WRITE_BASE_ADDRESS: u32 = 0x0400_0100;

    let instruction_word_count = 1 + serial_writes.len() * 2 + 1;
    let literal_word_count = 1 + serial_writes.len();
    let mut payload_words = Vec::with_capacity(instruction_word_count + literal_word_count);

    payload_words.push(arm_opcode_ldr_pc_relative(0, instruction_word_count as u32 * 4 - 8));
    for (write_index, serial_write) in serial_writes.iter().enumerate() {
        let literal_word_index = instruction_word_count + 1 + write_index;
        let ldr_instruction_index = 1 + write_index * 2;
        let literal_address = literal_word_index as u32 * 4;
        let pc_address = ldr_instruction_index as u32 * 4 + 8;

        payload_words.push(arm_opcode_ldr_pc_relative(1, literal_address - pc_address));
        payload_words.push(match serial_write {
            TestMultibootSerialWrite::Halfword { register_offset, .. } => arm_opcode_strh_r1_to_r0_plus_offset(*register_offset),
            TestMultibootSerialWrite::Word { register_offset, .. } => arm_opcode_str_r1_to_r0_plus_offset(*register_offset),
        });
    }
    payload_words.push(ARM_OPCODE_BRANCH_TO_SELF);
    payload_words.push(GBA_SERIAL_CONTROL_WRITE_BASE_ADDRESS);
    for serial_write in serial_writes {
        payload_words.push(match serial_write {
            TestMultibootSerialWrite::Halfword { value, .. } => u32::from(*value),
            TestMultibootSerialWrite::Word { value, .. } => *value,
        });
    }

    payload_words.into_iter().flat_map(u32::to_le_bytes).collect()
}

fn arm_opcode_ldr_pc_relative(
    destination_register: u8,
    byte_offset: u32,
) -> u32 {
    0xE59F_0000 | (u32::from(destination_register) << 12) | byte_offset
}

fn arm_opcode_strh_r1_to_r0_plus_offset(register_offset: u16) -> u32 {
    0xE1C0_10B0 | ((u32::from(register_offset) & 0x00F0) << 4) | (u32::from(register_offset) & 0x000F)
}

fn arm_opcode_str_r1_to_r0_plus_offset(register_offset: u16) -> u32 {
    0xE580_1000 | u32::from(register_offset)
}

pub(super) fn expect_game_boy_player_request(request: GbaLinkedSessionJoybusHostCommandRequest) -> GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest {
    match request {
        GbaLinkedSessionJoybusHostCommandRequest::GameBoyPlayer(request) => request,
    }
}

pub(super) fn expect_game_boy_player_serviced_command(
    serviced_command: GbaLinkedSessionServicedJoybusHostCommand
) -> GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand {
    match serviced_command {
        GbaLinkedSessionServicedJoybusHostCommand::GameBoyPlayer(serviced_command) => serviced_command,
    }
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
