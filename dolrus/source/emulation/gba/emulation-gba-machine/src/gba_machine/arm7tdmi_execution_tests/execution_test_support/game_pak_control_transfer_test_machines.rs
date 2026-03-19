use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterFile};

use super::super::super::GbaMachine;
use super::{
    ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE, ArmGamePakPrefetchControlTransferScenario, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE,
    GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, GBA_BIOS_BYTE_COUNT,
    GamePakPrefetchTargetOpcode, THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE, ThumbGamePakPrefetchControlTransferScenario, build_test_cartridge_rom,
    write_game_pak_prefetch_target_opcode, write_halfword, write_halfwords, write_waitcnt, write_word,
};

#[derive(Default)]
struct GamePakControlTransferMemoryWrites {
    halfword_writes: Vec<(u32, u16)>,
    word_writes: Vec<(u32, u32)>,
}

impl GamePakControlTransferMemoryWrites {
    fn push_halfword(
        &mut self,
        address: u32,
        value: u16,
    ) {
        self.halfword_writes.push((address, value));
    }

    fn push_word(
        &mut self,
        address: u32,
        value: u32,
    ) {
        self.word_writes.push((address, value));
    }

    fn queue_halfword_write(
        &mut self,
        rom_bytes: &mut [u8],
        address: u32,
        value: u16,
    ) {
        if let Some(rom_offset) = game_pak_test_rom_offset(address) {
            rom_bytes[rom_offset..rom_offset + 2].copy_from_slice(&value.to_le_bytes());
        } else {
            self.push_halfword(address, value);
        }
    }

    fn queue_word_write(
        &mut self,
        rom_bytes: &mut [u8],
        address: u32,
        value: u32,
    ) {
        if let Some(rom_offset) = game_pak_test_rom_offset(address) {
            rom_bytes[rom_offset..rom_offset + 4].copy_from_slice(&value.to_le_bytes());
        } else {
            self.push_word(address, value);
        }
    }

    fn apply_to_machine(
        self,
        machine: &mut GbaMachine,
    ) {
        for (address, value) in self.halfword_writes {
            write_halfword(machine, address, value);
        }
        for (address, value) in self.word_writes {
            write_word(machine, address, value);
        }
    }
}

fn skip_bios_load(_: &mut [u8]) -> bool {
    false
}

fn no_register_file_setup(_: &mut ArmRegisterFile) -> Result<(), DolrusError> {
    Ok(())
}

fn configure_thumb_execution_mode(register_file: &mut ArmRegisterFile) -> Result<(), DolrusError> {
    let mut program_status_register = register_file.program_status_register();
    program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
    register_file.apply_cpsr(program_status_register)
}

fn build_game_pak_control_transfer_test_machine_with_rom_setup<ConfigureRom, ConfigureBios, ConfigureRegisterFile>(
    waitcnt: u16,
    instruction_address: u32,
    program_counter_prefetch_offset: u32,
    configure_rom: ConfigureRom,
    configure_bios: ConfigureBios,
    register_writes: &[(usize, u32)],
    configure_register_file: ConfigureRegisterFile,
) -> GbaMachine
where
    ConfigureRom: FnOnce(&mut [u8], &mut GamePakControlTransferMemoryWrites),
    ConfigureBios: FnOnce(&mut [u8]) -> bool,
    ConfigureRegisterFile: FnOnce(&mut ArmRegisterFile) -> Result<(), DolrusError>,
{
    let mut machine = GbaMachine::new().unwrap();
    let mut bios_bytes = vec![0u8; GBA_BIOS_BYTE_COUNT];
    if configure_bios(&mut bios_bytes) {
        machine.load_bios_bytes(&bios_bytes).unwrap();
    }

    let mut rom_bytes = build_test_cartridge_rom(GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT);
    let mut memory_writes = GamePakControlTransferMemoryWrites::default();
    configure_rom(&mut rom_bytes, &mut memory_writes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    memory_writes.apply_to_machine(&mut machine);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            configure_register_file(register_file)?;
            for (register_index, value) in register_writes {
                register_file.write_register(*register_index, *value)?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + program_counter_prefetch_offset)
        })
        .unwrap();

    machine
}

pub(in super::super) fn build_arm_game_pak_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    build_arm_game_pak_single_control_transfer_test_machine(waitcnt, scenario, true)
}

pub(in super::super) fn build_arm_game_pak_control_transfer_test_machine(
    waitcnt: u16,
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    build_arm_game_pak_single_control_transfer_test_machine(waitcnt, scenario, false)
}

pub(in super::super) fn build_arm_game_pak_status_restoring_register_move_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_status_restoring_data_processing_program_counter_test_machine(
        waitcnt,
        0xE1B0_F002,
        &[(2, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)],
        Some(GamePakPrefetchTargetOpcode::Thumb(0x2505)),
        None,
        true,
    )
}

pub(in super::super) fn build_arm_game_pak_status_restoring_immediate_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_status_restoring_data_processing_program_counter_test_machine(waitcnt, 0xE3B0_F001, &[], None, Some(0x2505), true)
}

pub(in super::super) fn build_arm_game_pak_status_restoring_register_move_program_counter_control_transfer_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_status_restoring_data_processing_program_counter_test_machine(
        waitcnt,
        0xE1B0_F002,
        &[(2, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)],
        Some(GamePakPrefetchTargetOpcode::Thumb(0x2505)),
        None,
        false,
    )
}

pub(in super::super) fn build_arm_game_pak_status_restoring_immediate_program_counter_control_transfer_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_status_restoring_data_processing_program_counter_test_machine(waitcnt, 0xE3B0_F001, &[], None, Some(0x2505), false)
}

pub(in super::super) fn build_arm_game_pak_program_counter_load_prefetch_test_machine(
    opcode: u32,
    loaded_value: u32,
    writeback: bool,
    waitcnt: u16,
) -> GbaMachine {
    build_arm_game_pak_program_counter_load_test_machine(
        opcode,
        loaded_value,
        writeback,
        waitcnt,
        Some(GamePakPrefetchTargetOpcode::Arm(0xE3A0_3003)),
        None,
    )
}

pub(in super::super) fn build_arm_game_pak_load_multiple_program_counter_control_transfer_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_block_transfer_program_counter_test_machine(
        waitcnt,
        0x0200_0840,
        0xE8B0_8002,
        0x0800_0100,
        [0xAAAA_0001, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS],
        GamePakPrefetchTargetOpcode::Arm(0xE3A0_3003),
        false,
    )
}

pub(in super::super) fn build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_block_transfer_program_counter_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        0xE8B0_8002,
        0x0300_0100,
        [0xAAAA_0001, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS],
        GamePakPrefetchTargetOpcode::Arm(0xE3A0_3003),
        false,
    )
}

pub(in super::super) fn build_arm_game_pak_special_load_multiple_program_counter_control_transfer_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_block_transfer_program_counter_test_machine(
        waitcnt,
        0x0200_0860,
        0xE8D0_8002,
        0x0800_0100,
        [0xBBBB_0002, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1],
        GamePakPrefetchTargetOpcode::Thumb(0x2207),
        true,
    )
}

pub(in super::super) fn build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_block_transfer_program_counter_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        0xE8D0_8002,
        0x0300_0100,
        [0xBBBB_0002, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1],
        GamePakPrefetchTargetOpcode::Thumb(0x2207),
        true,
    )
}

pub(in super::super) fn build_thumb_game_pak_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    build_thumb_game_pak_single_control_transfer_test_machine(waitcnt, scenario, true)
}

pub(in super::super) fn build_thumb_game_pak_control_transfer_test_machine(
    waitcnt: u16,
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    build_thumb_game_pak_single_control_transfer_test_machine(waitcnt, scenario, false)
}

pub(in super::super) fn build_thumb_game_pak_pop_program_counter_control_transfer_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_pop_program_counter_test_machine(waitcnt, 0x0200_0880, 0x0800_0100)
}

pub(in super::super) fn build_thumb_game_pak_pop_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_pop_program_counter_test_machine(waitcnt, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, 0x0300_0100)
}

pub(in super::super) fn build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(
    opcode: u32,
    loaded_value: u32,
    writeback: bool,
    waitcnt: u16,
) -> GbaMachine {
    build_arm_game_pak_program_counter_load_test_machine(opcode, loaded_value, writeback, waitcnt, None, Some(0xE3A0_3003))
}

fn build_arm_game_pak_program_counter_load_test_machine(
    opcode: u32,
    loaded_value: u32,
    writeback: bool,
    waitcnt: u16,
    game_pak_target_opcode: Option<GamePakPrefetchTargetOpcode>,
    bios_target_opcode: Option<u32>,
) -> GbaMachine {
    let data_address = 0x0300_0100;
    let data_write_address = data_address + if writeback { 4 } else { 0 };
    let register_writes = [(0, data_address)];

    build_game_pak_control_transfer_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        8,
        |rom_bytes, memory_writes| {
            rom_bytes[0x0000..0x0004].copy_from_slice(&opcode.to_le_bytes());
            if let Some(target_opcode) = game_pak_target_opcode {
                write_game_pak_prefetch_target_opcode(rom_bytes, target_opcode);
            }
            memory_writes.push_word(data_write_address, loaded_value);
        },
        |bios_bytes| {
            if let Some(target_opcode) = bios_target_opcode {
                bios_bytes[0x0020..0x0024].copy_from_slice(&target_opcode.to_le_bytes());
                true
            } else {
                false
            }
        },
        &register_writes,
        no_register_file_setup,
    )
}

fn build_arm_game_pak_status_restoring_data_processing_program_counter_test_machine(
    waitcnt: u16,
    opcode: u32,
    register_writes: &[(usize, u32)],
    game_pak_target_opcode: Option<GamePakPrefetchTargetOpcode>,
    bios_target_opcode: Option<u16>,
    include_prefetch_source: bool,
) -> GbaMachine {
    build_game_pak_control_transfer_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        8,
        |rom_bytes, memory_writes| {
            let opcode_offset = if include_prefetch_source {
                rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE.to_le_bytes());
                0x0004
            } else {
                0x0000
            };
            rom_bytes[opcode_offset..opcode_offset + 4].copy_from_slice(&opcode.to_le_bytes());
            if let Some(target_opcode) = game_pak_target_opcode {
                write_game_pak_prefetch_target_opcode(rom_bytes, target_opcode);
            }
            if include_prefetch_source {
                memory_writes.push_word(GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
            }
        },
        |bios_bytes| {
            if let Some(target_opcode) = bios_target_opcode {
                bios_bytes[0x0000..0x0002].copy_from_slice(&target_opcode.to_le_bytes());
            }
            true
        },
        register_writes,
        |register_file| {
            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;

            let mut current_program_status_register = register_file.program_status_register();
            current_program_status_register.set_zero(true);
            current_program_status_register.set_overflow(true);
            register_file.apply_cpsr(current_program_status_register)?;

            let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
            saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
            saved_program_status_register.set_carry(true);
            register_file.set_saved_program_status_register(saved_program_status_register)?;

            if include_prefetch_source {
                register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            }
            Ok(())
        },
    )
}

fn build_arm_game_pak_block_transfer_program_counter_test_machine(
    waitcnt: u16,
    instruction_address: u32,
    instruction_opcode: u32,
    data_address: u32,
    loaded_words: [u32; 2],
    target_opcode: GamePakPrefetchTargetOpcode,
    restore_thumb_state: bool,
) -> GbaMachine {
    let register_writes = [(0, data_address)];

    build_game_pak_control_transfer_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        8,
        |rom_bytes, memory_writes| {
            memory_writes.queue_word_write(rom_bytes, instruction_address, instruction_opcode);
            memory_writes.queue_word_write(rom_bytes, data_address, loaded_words[0]);
            memory_writes.queue_word_write(rom_bytes, data_address + 4, loaded_words[1]);
            write_game_pak_prefetch_target_opcode(rom_bytes, target_opcode);
        },
        skip_bios_load,
        &register_writes,
        |register_file| {
            if restore_thumb_state {
                register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
                let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
                saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
                saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
                register_file.set_saved_program_status_register(saved_program_status_register)?;
            }
            Ok(())
        },
    )
}

fn build_arm_game_pak_single_control_transfer_test_machine(
    waitcnt: u16,
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
    include_prefetch_source: bool,
) -> GbaMachine {
    let ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode,
        target_opcode,
        register_writes,
    } = scenario;

    build_game_pak_control_transfer_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        8,
        |rom_bytes, memory_writes| {
            let control_transfer_offset = if include_prefetch_source {
                rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE.to_le_bytes());
                0x0004
            } else {
                0x0000
            };
            rom_bytes[control_transfer_offset..control_transfer_offset + 4].copy_from_slice(&control_transfer_opcode.to_le_bytes());
            write_game_pak_prefetch_target_opcode(rom_bytes, target_opcode);
            if include_prefetch_source {
                memory_writes.push_word(GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
            }
        },
        skip_bios_load,
        register_writes,
        |register_file| {
            if include_prefetch_source {
                register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            }
            Ok(())
        },
    )
}

fn build_thumb_game_pak_pop_program_counter_test_machine(
    waitcnt: u16,
    instruction_address: u32,
    data_address: u32,
) -> GbaMachine {
    let register_writes = [(13, data_address)];

    build_game_pak_control_transfer_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        4,
        |rom_bytes, memory_writes| {
            memory_writes.queue_halfword_write(rom_bytes, instruction_address, 0xBD01);
            memory_writes.queue_word_write(rom_bytes, data_address, 0xCAFE_BABE);
            memory_writes.queue_word_write(rom_bytes, data_address + 4, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1);
            write_game_pak_prefetch_target_opcode(rom_bytes, GamePakPrefetchTargetOpcode::Thumb(0x2105));
        },
        skip_bios_load,
        &register_writes,
        configure_thumb_execution_mode,
    )
}

fn build_thumb_game_pak_single_control_transfer_test_machine(
    waitcnt: u16,
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
    include_prefetch_source: bool,
) -> GbaMachine {
    let ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes,
        target_opcode,
        register_writes,
    } = scenario;

    build_game_pak_control_transfer_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        4,
        |rom_bytes, memory_writes| {
            let control_transfer_offset = if include_prefetch_source {
                write_halfwords(rom_bytes, 0x0000, &[THUMB_GAME_PAK_PREFETCH_SOURCE_OPCODE]);
                0x0002
            } else {
                0x0000
            };
            write_halfwords(rom_bytes, control_transfer_offset, control_transfer_opcodes);
            write_game_pak_prefetch_target_opcode(rom_bytes, target_opcode);
            if include_prefetch_source {
                memory_writes.push_word(GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
            }
        },
        skip_bios_load,
        register_writes,
        |register_file| {
            configure_thumb_execution_mode(register_file)?;
            if include_prefetch_source {
                register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            }
            Ok(())
        },
    )
}

fn game_pak_test_rom_offset(address: u32) -> Option<usize> {
    let rom_offset = usize::try_from(address.checked_sub(GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS)?).unwrap();

    (rom_offset < GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT).then_some(rom_offset)
}
