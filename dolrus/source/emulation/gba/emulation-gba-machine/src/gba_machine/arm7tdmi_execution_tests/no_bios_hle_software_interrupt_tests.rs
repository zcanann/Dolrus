use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_gba_firmware::{GBA_FIRMWARE_BIOS_BYTE_COUNT, GBA_OFFICIAL_BIOS_CHECKSUM};
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{
    GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_JOYSTAT_OFFSET,
    GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_REGISTER_SIOCNT_OFFSET, GBA_IO_REGISTER_SOUNDBIAS_OFFSET, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET,
    GBA_IO_REGISTER_WAITCNT_OFFSET,
};

use super::super::GbaMachine;
use super::super::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;
use super::execution_test_support::{build_test_cartridge_rom, write_halfword, write_word};
use crate::gba_machine_arm7tdmi_instruction_step::GbaMachineArm7tdmiInstructionExecutionOutcome;
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

const ARM_REGISTER_RAM_RESET_OPCODE: u32 = 0xEF00_0001;
const ARM_BG_AFFINE_SET_OPCODE: u32 = 0xEF00_000E;
const ARM_BIT_UNPACK_OPCODE: u32 = 0xEF00_0010;
const ARM_CPU_SET_OPCODE: u32 = 0xEF00_000B;
const ARM_DIV_OPCODE: u32 = 0xEF00_0006;
const ARM_DIFF_8BIT_UNFILTER_WRAM_OPCODE: u32 = 0xEF00_0016;
const ARM_DIFF_16BIT_UNFILTER_OPCODE: u32 = 0xEF00_0018;
const ARM_HUFF_UNCOMP_OPCODE: u32 = 0xEF00_0013;
const ARM_LZ77_UNCOMP_WRAM_OPCODE: u32 = 0xEF00_0011;
const ARM_MIDI_KEY_2_FREQ_OPCODE: u32 = 0xEF00_001F;
const ARM_OBJ_AFFINE_SET_OPCODE: u32 = 0xEF00_000F;
const ARM_ARC_TAN2_OPCODE: u32 = 0xEF00_000A;
const ARM_RL_UNCOMP_WRAM_OPCODE: u32 = 0xEF00_0014;
const ARM_SQRT_OPCODE: u32 = 0xEF00_0008;
const THUMB_REGISTER_RAM_RESET_OPCODE: u16 = 0xDF01;
const THUMB_ARC_TAN_OPCODE: u16 = 0xDF09;
const THUMB_BIT_UNPACK_OPCODE: u16 = 0xDF10;
const THUMB_CPU_FAST_SET_OPCODE: u16 = 0xDF0C;
const THUMB_DIV_ARM_OPCODE: u16 = 0xDF07;
const THUMB_DIFF_8BIT_UNFILTER_VRAM_OPCODE: u16 = 0xDF17;
const THUMB_GET_BIOS_CHECKSUM_OPCODE: u16 = 0xDF0D;
const THUMB_HUFF_UNCOMP_OPCODE: u16 = 0xDF13;
const THUMB_INTR_WAIT_OPCODE: u16 = 0xDF04;
const THUMB_LZ77_UNCOMP_VRAM_OPCODE: u16 = 0xDF12;
const THUMB_MIDI_KEY_2_FREQ_OPCODE: u16 = 0xDF1F;
const THUMB_RL_UNCOMP_VRAM_OPCODE: u16 = 0xDF15;
const THUMB_VBLANK_INTR_WAIT_OPCODE: u16 = 0xDF05;
const ARM_FALLTHROUGH_MOV_R1_OPCODE: u32 = 0xE3A0_1007;
const ARM_FALLTHROUGH_MOV_R4_OPCODE: u32 = 0xE3A0_4009;
const THUMB_FALLTHROUGH_MOVS_R1_OPCODE: u16 = 0x2105;
const THUMB_FALLTHROUGH_MOVS_R4_OPCODE: u16 = 0x2406;
const GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS: u32 = 0x03FF_FFF8;

#[test]
fn arm_skip_bios_register_ram_reset_uses_hle_and_falls_through_to_the_next_rom_instruction() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_REGISTER_RAM_RESET_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R1_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, 0x0200_0100, 0xAABB_CCDD);
    write_word(&mut machine, 0x0300_0100, 0x1122_3344);
    write_word(&mut machine, 0x0500_0000, 0x5566_7788);
    write_word(&mut machine, 0x0600_0000, 0x99AA_BBCC);
    write_word(&mut machine, 0x0700_0000, 0xDDEE_FF11);
    machine.memory_map.write_u8(0x0300_7E00, 0x5A).unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(6);
    machine.active_game_pak_irq_entry_delay_cycles = Some(2);
    machine.pending_game_pak_irq_entry_delay_cycles = Some(4);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOCNT_OFFSET), 0x1234)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_RCNT_OFFSET), 0x5678)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET), 0x0038)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), 0x0080)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDBIAS_OFFSET), 0x0345)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET), 0xFFFF)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), 0x0001)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), 0x0001)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 0x0001)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0xFF)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_REGISTER_RAM_RESET_OPCODE);
    assert!(matches!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::RegisterRamReset { reset_flags: 0xFF })
    ));
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );
    assert_eq!(machine.memory_map.read_u8(0x0200_0100).unwrap(), 0x00);
    assert_eq!(machine.memory_map.read_u8(0x0300_0100).unwrap(), 0x00);
    assert_eq!(machine.memory_map.read_u8(0x0300_7E00).unwrap(), 0x5A);
    assert_eq!(machine.memory_map.read_u8(0x0500_0000).unwrap(), 0x00);
    assert_eq!(machine.memory_map.read_u8(0x0600_0000).unwrap(), 0x00);
    assert_eq!(machine.memory_map.read_u8(0x0700_0000).unwrap(), 0x00);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SIOCNT_OFFSET))?, 0x0000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_RCNT_OFFSET))?, 0x8000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?, 0x0000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET))?, 0x0000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUNDBIAS_OFFSET))?, 0x0200);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET))?, 0x0080);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET))?, 0x0000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET))?, 0x0000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET))?, 0x0000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET))?, 0x0000);
            Ok(())
        })
        .unwrap();

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R1_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 7);
}

#[test]
fn thumb_register_ram_reset_uses_hle_without_a_loaded_bios_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0100;
    write_halfword(&mut machine, instruction_address, THUMB_REGISTER_RAM_RESET_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SIOCNT_OFFSET), 0x1234))
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0x20)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_REGISTER_RAM_RESET_OPCODE));
    assert!(matches!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::RegisterRamReset { reset_flags: 0x20 })
    ));
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SIOCNT_OFFSET))?, 0x0000);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_RCNT_OFFSET))?, 0x8000);
            Ok(())
        })
        .unwrap();

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R1_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 5);
}

#[test]
fn thumb_intr_wait_returns_immediately_when_the_requested_interrupt_was_already_acknowledged() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0020;
    write_halfword(&mut machine, instruction_address, THUMB_INTR_WAIT_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    write_halfword(&mut machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, GbaInterruptKind::VBlank.bit_mask());
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(1, u32::from(GbaInterruptKind::VBlank.bit_mask()))?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_INTR_WAIT_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::IntrWait {
            discard_existing: false,
            interrupt_mask: GbaInterruptKind::VBlank.bit_mask(),
        })
    );
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(
        machine
            .memory_map
            .load(GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap() as u16,
        0
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );
}

#[test]
fn thumb_vblank_intr_wait_discards_old_acknowledged_vblank_flags_and_enters_halt() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0040;
    write_halfword(&mut machine, instruction_address, THUMB_VBLANK_INTR_WAIT_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    write_halfword(&mut machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, GbaInterruptKind::VBlank.bit_mask());
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_VBLANK_INTR_WAIT_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::VBlankIntrWait)
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine
            .memory_map
            .load(GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap() as u16,
        0
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );
}

#[test]
fn arm_skip_bios_div_updates_r0_r1_and_r3_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_DIV_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 42)?;
            register_file.write_register(1, 5)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_DIV_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Div { numerator: 42, denominator: 5 })
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 8);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 8);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R4_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 9);
}

#[test]
fn thumb_skip_bios_div_arm_swaps_operands_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_halfword(&mut machine, instruction_address, THUMB_DIV_ARM_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 3)?;
            register_file.write_register(1, (-20i32) as u32)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_DIV_ARM_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::DivArm {
            numerator: (-20i32) as u32,
            denominator: 3,
        })
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), (-6i32) as u32);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), (-2i32) as u32);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 6);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R1_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 5);
}

#[test]
fn arm_skip_bios_sqrt_updates_r0_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_SQRT_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R1_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 144)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_SQRT_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Sqrt { input: 144 })
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 12);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R1_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 7);
}

#[test]
fn thumb_skip_bios_arc_tan_updates_scratch_registers_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_halfword(&mut machine, instruction_address, THUMB_ARC_TAN_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_ARC_TAN_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::ArcTan { input: 0 })
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_A2F9);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R4_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 6);
}

#[test]
fn arm_skip_bios_arc_tan2_handles_axis_inputs_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_ARC_TAN2_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(1, (-1i32) as u32)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_ARC_TAN2_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::ArcTan2 { x: 0, y: (-1i32) as u32 })
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0000_C000);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), (-1i32) as u32);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0170);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R4_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 9);
}

#[test]
fn thumb_skip_bios_get_bios_checksum_sets_expected_registers_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_halfword(&mut machine, instruction_address, THUMB_GET_BIOS_CHECKSUM_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_GET_BIOS_CHECKSUM_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::GetBiosChecksum)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), GBA_OFFICIAL_BIOS_CHECKSUM);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), GBA_FIRMWARE_BIOS_BYTE_COUNT as u32);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R1_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 5);
}

#[test]
fn arm_skip_bios_midi_key_2_freq_reads_the_key_argument_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_MIDI_KEY_2_FREQ_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&0x0000_8000u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 192)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(3, 0xCAFE_BABE)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_MIDI_KEY_2_FREQ_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::MidiKey2Freq {
            key_argument_address: 0x0800_0100,
            pitch: 192,
            fractional_key: 0,
        })
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0001_0000);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 192);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0xCAFE_BABE);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R4_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 9);
}

#[test]
fn thumb_skip_bios_midi_key_2_freq_uses_fractional_pitch_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let key_argument_address = 0x0200_0040;
    write_halfword(&mut machine, instruction_address, THUMB_MIDI_KEY_2_FREQ_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    write_word(&mut machine, key_argument_address + 4, 0x0000_6000);
    let expected_frequency = midi_key_2_freq_expected(0x0000_6000, 180, 128);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, key_argument_address)?;
            register_file.write_register(1, 180)?;
            register_file.write_register(2, 128)?;
            register_file.write_register(3, 0x1234_5678)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_MIDI_KEY_2_FREQ_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::MidiKey2Freq {
            key_argument_address,
            pitch: 180,
            fractional_key: 128,
        })
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), expected_frequency);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 180);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 128);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x1234_5678);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R1_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 5);
}

#[test]
fn arm_skip_bios_cpu_set_copies_words_into_ewram_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_CPU_SET_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x1122_3344u32.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&0x5566_7788u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0100)?;
            register_file.write_register(2, 0x0400_0002)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_CPU_SET_OPCODE);
    assert!(matches!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::CpuSet {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0100,
            control: 0x0400_0002,
        })
    ));
    assert_eq!(read_word(&mut machine, 0x0200_0100), 0x1122_3344);
    assert_eq!(read_word(&mut machine, 0x0200_0104), 0x5566_7788);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0108);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_0108);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0170);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R4_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 9);
}

#[test]
fn thumb_skip_bios_cpu_fast_set_fill_rounds_up_to_eight_words_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let source_address = 0x0200_0040;
    let destination_address = 0x0200_0100;
    write_halfword(&mut machine, instruction_address, THUMB_CPU_FAST_SET_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    write_word(&mut machine, source_address, 0xA1B2_C3D4);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(2, 0x0100_0001)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_CPU_FAST_SET_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::CpuFastSet {
            source_address,
            destination_address,
            control: 0x0100_0001,
        })
    );
    for word_index in 0..8 {
        assert_eq!(read_word(&mut machine, destination_address + (word_index * 4)), 0xA1B2_C3D4);
    }
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), source_address);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), destination_address + 32);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), destination_address + 32);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R4_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 6);
}

#[test]
fn arm_skip_bios_bit_unpack_expands_packed_two_bit_values_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_BIT_UNPACK_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R1_OPCODE.to_le_bytes());
    rom_bytes[0x0100] = 0xE4;
    rom_bytes[0x0120..0x0122].copy_from_slice(&1u16.to_le_bytes());
    rom_bytes[0x0122] = 2;
    rom_bytes[0x0123] = 8;
    rom_bytes[0x0124..0x0128].copy_from_slice(&0u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0180)?;
            register_file.write_register(2, 0x0800_0120)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_BIT_UNPACK_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::BitUnPack {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0180,
            info_address: 0x0800_0120,
        })
    );
    assert_eq!(read_word(&mut machine, 0x0200_0180), 0x0302_0100);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0101);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_0184);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x0800_0120);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R1_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 7);
}

#[test]
fn thumb_skip_bios_bit_unpack_applies_bias_to_zero_values_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let source_address = 0x0200_0040;
    let destination_address = 0x0200_0140;
    let info_address = 0x0200_0060;
    write_halfword(&mut machine, instruction_address, THUMB_BIT_UNPACK_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    machine.memory_map.write_u8(source_address, 0x20).unwrap();
    write_halfword(&mut machine, info_address, 1);
    machine.memory_map.write_u8(info_address + 2, 4).unwrap();
    machine.memory_map.write_u8(info_address + 3, 16).unwrap();
    write_word(&mut machine, info_address + 4, 0x8000_0010);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(2, info_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_BIT_UNPACK_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::BitUnPack {
            source_address,
            destination_address,
            info_address,
        })
    );
    assert_eq!(read_halfword(&mut machine, destination_address), 0x0010);
    assert_eq!(read_halfword(&mut machine, destination_address + 2), 0x0012);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), source_address + 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), destination_address + 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), info_address);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R4_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 6);
}

#[test]
fn arm_skip_bios_bg_affine_set_writes_affine_parameters_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_BG_AFFINE_SET_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x0000_1800u32.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&0x0000_2000u32.to_le_bytes());
    rom_bytes[0x0108..0x010A].copy_from_slice(&4u16.to_le_bytes());
    rom_bytes[0x010A..0x010C].copy_from_slice(&6u16.to_le_bytes());
    rom_bytes[0x010C..0x010E].copy_from_slice(&0x0200u16.to_le_bytes());
    rom_bytes[0x010E..0x0110].copy_from_slice(&0x0100u16.to_le_bytes());
    rom_bytes[0x0110..0x0112].copy_from_slice(&0u16.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0200)?;
            register_file.write_register(2, 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_BG_AFFINE_SET_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::BgAffineSet {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0200,
            transform_count: 1,
        })
    );
    assert_eq!(read_halfword(&mut machine, 0x0200_0200), 0x0200);
    assert_eq!(read_halfword(&mut machine, 0x0200_0202), 0x0000);
    assert_eq!(read_halfword(&mut machine, 0x0200_0204), 0x0000);
    assert_eq!(read_halfword(&mut machine, 0x0200_0206), 0x0100);
    assert_eq!(read_word(&mut machine, 0x0200_0208), 0x0000_1000);
    assert_eq!(read_word(&mut machine, 0x0200_020C), 0x0000_1A00);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0100);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_0200);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R4_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 9);
}

#[test]
fn arm_skip_bios_obj_affine_set_respects_destination_stride_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_OBJ_AFFINE_SET_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R1_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0102].copy_from_slice(&0x0100u16.to_le_bytes());
    rom_bytes[0x0102..0x0104].copy_from_slice(&0x0200u16.to_le_bytes());
    rom_bytes[0x0104..0x0106].copy_from_slice(&0x4000u16.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0240)?;
            register_file.write_register(2, 1)?;
            register_file.write_register(3, 8)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_OBJ_AFFINE_SET_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::ObjAffineSet {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0240,
            transform_count: 1,
            destination_stride: 8,
        })
    );
    assert_eq!(read_halfword(&mut machine, 0x0200_0240), 0x0000);
    assert_eq!(read_halfword(&mut machine, 0x0200_0248), 0xFF00);
    assert_eq!(read_halfword(&mut machine, 0x0200_0250), 0x0200);
    assert_eq!(read_halfword(&mut machine, 0x0200_0258), 0x0000);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0100);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_0240);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 8);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R1_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 7);
}

#[test]
fn arm_skip_bios_diff_8bit_unfilter_wram_restores_bytes_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_DIFF_8BIT_UNFILTER_WRAM_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R1_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x0000_0308u32.to_le_bytes());
    rom_bytes[0x0104] = 0x10;
    rom_bytes[0x0105] = 0x05;
    rom_bytes[0x0106] = 0xF0;

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_01A0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_DIFF_8BIT_UNFILTER_WRAM_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterWram {
            source_address: 0x0800_0100,
            destination_address: 0x0200_01A0,
        })
    );
    assert_eq!(machine.memory_map.read_u8(0x0200_01A0).unwrap(), 0x10);
    assert_eq!(machine.memory_map.read_u8(0x0200_01A1).unwrap(), 0x15);
    assert_eq!(machine.memory_map.read_u8(0x0200_01A2).unwrap(), 0x05);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0107);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_01A3);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R1_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 7);
}

#[test]
fn thumb_skip_bios_diff_8bit_unfilter_vram_packs_halfwords_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let compressed_source_address = 0x0200_0080;
    let destination_address = 0x0600_0040;
    write_halfword(&mut machine, instruction_address, THUMB_DIFF_8BIT_UNFILTER_VRAM_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    write_word(&mut machine, compressed_source_address, 0x0000_0408);
    machine
        .memory_map
        .write_u8(compressed_source_address + 4, 0xA1)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 5, 0x11)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 6, 0xEE)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 7, 0x22)
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, compressed_source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_DIFF_8BIT_UNFILTER_VRAM_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterVram {
            source_address: compressed_source_address,
            destination_address,
        })
    );
    assert_eq!(read_halfword(&mut machine, destination_address), 0xB2A1);
    assert_eq!(read_halfword(&mut machine, destination_address + 2), 0xC2A0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), compressed_source_address + 8);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), destination_address + 4);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R4_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 6);
}

#[test]
fn arm_skip_bios_diff_16bit_unfilter_restores_halfwords_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_DIFF_16BIT_UNFILTER_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x0000_0408u32.to_le_bytes());
    rom_bytes[0x0104..0x0106].copy_from_slice(&0x1234u16.to_le_bytes());
    rom_bytes[0x0106..0x0108].copy_from_slice(&0x0102u16.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_01C0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_DIFF_16BIT_UNFILTER_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Diff16BitUnFilter {
            source_address: 0x0800_0100,
            destination_address: 0x0200_01C0,
        })
    );
    assert_eq!(read_halfword(&mut machine, 0x0200_01C0), 0x1234);
    assert_eq!(read_halfword(&mut machine, 0x0200_01C2), 0x1336);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0108);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_01C4);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R4_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 9);
}

#[test]
fn arm_skip_bios_lz77_uncomp_wram_copies_uncompressed_bytes_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_LZ77_UNCOMP_WRAM_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R1_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x0000_0310u32.to_le_bytes());
    rom_bytes[0x0104] = 0x00;
    rom_bytes[0x0105] = 0x12;
    rom_bytes[0x0106] = 0x34;
    rom_bytes[0x0107] = 0x56;

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0100)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_LZ77_UNCOMP_WRAM_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Lz77UnCompWram {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0100,
        })
    );
    assert_eq!(machine.memory_map.read_u8(0x0200_0100).unwrap(), 0x12);
    assert_eq!(machine.memory_map.read_u8(0x0200_0101).unwrap(), 0x34);
    assert_eq!(machine.memory_map.read_u8(0x0200_0102).unwrap(), 0x56);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0108);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_0103);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0000);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R1_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 7);
}

#[test]
fn arm_skip_bios_huff_uncomp_expands_eight_bit_symbols_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_HUFF_UNCOMP_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x0000_0428u32.to_le_bytes());
    rom_bytes[0x0104] = 0x01;
    rom_bytes[0x0105] = 0xC0;
    rom_bytes[0x0106] = 0x11;
    rom_bytes[0x0107] = 0x22;
    rom_bytes[0x0108..0x010C].copy_from_slice(&0x5000_0000u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0160)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_HUFF_UNCOMP_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::HuffUnComp {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0160,
        })
    );
    assert_eq!(read_word(&mut machine, 0x0200_0160), 0x2211_2211);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_010C);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_0164);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R4_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 9);
}

#[test]
fn thumb_skip_bios_huff_uncomp_expands_four_bit_symbols_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let compressed_source_address = 0x0200_0040;
    let destination_address = 0x0200_0180;
    write_halfword(&mut machine, instruction_address, THUMB_HUFF_UNCOMP_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    write_word(&mut machine, compressed_source_address, 0x0000_0444);
    machine
        .memory_map
        .write_u8(compressed_source_address + 4, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 5, 0xC0)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 6, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 7, 0x0A)
        .unwrap();
    write_word(&mut machine, compressed_source_address + 8, 0x5A00_0000);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, compressed_source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_HUFF_UNCOMP_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::HuffUnComp {
            source_address: compressed_source_address,
            destination_address,
        })
    );
    assert_eq!(read_word(&mut machine, destination_address), 0x1A1A_A1A1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), compressed_source_address + 12);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), destination_address + 4);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R1_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 5);
}

#[test]
fn thumb_skip_bios_lz77_uncomp_vram_packs_halfwords_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let compressed_source_address = 0x0200_0040;
    let destination_address = 0x0600_0000;
    write_halfword(&mut machine, instruction_address, THUMB_LZ77_UNCOMP_VRAM_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R4_OPCODE);
    write_word(&mut machine, compressed_source_address, 0x0000_0410);
    machine
        .memory_map
        .write_u8(compressed_source_address + 4, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 5, 0xA1)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 6, 0xB2)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 7, 0xC3)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 8, 0xD4)
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, compressed_source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_LZ77_UNCOMP_VRAM_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::Lz77UnCompVram {
            source_address: compressed_source_address,
            destination_address,
        })
    );
    assert_eq!(read_halfword(&mut machine, destination_address), 0xB2A1);
    assert_eq!(read_halfword(&mut machine, destination_address + 2), 0xD4C3);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), compressed_source_address + 9);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), destination_address + 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0000);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R4_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 6);
}

#[test]
fn arm_skip_bios_rl_uncomp_wram_expands_runs_and_keeps_arm_fallthrough_execution() {
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&ARM_RL_UNCOMP_WRAM_OPCODE.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&ARM_FALLTHROUGH_MOV_R4_OPCODE.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x0000_0430u32.to_le_bytes());
    rom_bytes[0x0104] = 0x81;
    rom_bytes[0x0105] = 0x5A;

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0120)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), ARM_RL_UNCOMP_WRAM_OPCODE);
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::RlUnCompWram {
            source_address: 0x0800_0100,
            destination_address: 0x0200_0120,
        })
    );
    assert_eq!(machine.memory_map.read_u8(0x0200_0120).unwrap(), 0x5A);
    assert_eq!(machine.memory_map.read_u8(0x0200_0121).unwrap(), 0x5A);
    assert_eq!(machine.memory_map.read_u8(0x0200_0122).unwrap(), 0x5A);
    assert_eq!(machine.memory_map.read_u8(0x0200_0123).unwrap(), 0x5A);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0800_0106);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0200_0124);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(fallthrough_step.opcode_bits(), ARM_FALLTHROUGH_MOV_R4_OPCODE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 9);
}

#[test]
fn thumb_skip_bios_rl_uncomp_vram_zero_pads_to_a_word_boundary_and_keeps_thumb_fallthrough_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    let compressed_source_address = 0x0200_0060;
    let destination_address = 0x0600_0020;
    write_halfword(&mut machine, instruction_address, THUMB_RL_UNCOMP_VRAM_OPCODE);
    write_halfword(&mut machine, instruction_address + 2, THUMB_FALLTHROUGH_MOVS_R1_OPCODE);
    write_word(&mut machine, compressed_source_address, 0x0000_0230);
    machine
        .memory_map
        .write_u8(compressed_source_address + 4, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 5, 0x11)
        .unwrap();
    machine
        .memory_map
        .write_u8(compressed_source_address + 6, 0x22)
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, compressed_source_address)?;
            register_file.write_register(1, destination_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), u32::from(THUMB_RL_UNCOMP_VRAM_OPCODE));
    assert_eq!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt::RlUnCompVram {
            source_address: compressed_source_address,
            destination_address,
        })
    );
    assert_eq!(read_halfword(&mut machine, destination_address), 0x2211);
    assert_eq!(read_halfword(&mut machine, destination_address + 2), 0x0000);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), compressed_source_address + 7);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), destination_address + 4);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );

    let fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fallthrough_step.instruction_address(), instruction_address + 2);
    assert_eq!(fallthrough_step.opcode_bits(), u32::from(THUMB_FALLTHROUGH_MOVS_R1_OPCODE));
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 5);
}

fn read_word(
    machine: &mut GbaMachine,
    address: u32,
) -> u32 {
    machine
        .memory_map
        .load(address, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap()
}

fn read_halfword(
    machine: &mut GbaMachine,
    address: u32,
) -> u16 {
    machine
        .memory_map
        .load(address, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap() as u16
}

fn midi_key_2_freq_expected(
    key: u32,
    pitch: u32,
    fractional_key: u32,
) -> u32 {
    let exponent = (180.0_f32 - pitch as f32 - (fractional_key as f32 / 256.0_f32)) / 12.0_f32;
    (key as f32 / exponent.exp2()) as u32
}
