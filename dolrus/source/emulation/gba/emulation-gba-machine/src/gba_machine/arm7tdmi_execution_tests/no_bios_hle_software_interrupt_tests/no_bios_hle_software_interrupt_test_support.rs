pub(super) use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
pub(super) use emulation_arm_core::{
    ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode,
};
pub(super) use emulation_gba_firmware::{
    GBA_FIRMWARE_BIOS_BYTE_COUNT, GBA_FIRMWARE_HLE_SOFTWARE_INTERRUPT_PREFETCH_WORD, GBA_HLE_BIOS_NOP_CALL_LOCAL_ADDRESS, GBA_OFFICIAL_BIOS_CHECKSUM,
};
pub(super) use emulation_gba_interrupts::GbaInterruptKind;
pub(super) use emulation_gba_io::{
    GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_JOYSTAT_OFFSET,
    GBA_IO_REGISTER_POSTFLG_OFFSET, GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_REGISTER_SIOCNT_OFFSET, GBA_IO_REGISTER_SOUNDBIAS_OFFSET,
    GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET,
};

pub(super) use crate::gba_machine::GbaMachine;
pub(super) use crate::gba_machine::arm7tdmi_execution_tests::execution_test_support::{build_test_cartridge_rom, write_halfword, write_word};
pub(super) use crate::gba_machine::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;
pub(super) use crate::gba_machine_arm7tdmi_instruction_step::GbaMachineArm7tdmiInstructionExecutionOutcome;
pub(super) use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

pub(super) const ARM_REGISTER_RAM_RESET_OPCODE: u32 = 0xEF00_0001;
pub(super) const ARM_SOFT_RESET_OPCODE: u32 = 0xEF00_0000;
pub(super) const ARM_HALT_OPCODE: u32 = 0xEF00_0002;
pub(super) const ARM_BG_AFFINE_SET_OPCODE: u32 = 0xEF00_000E;
pub(super) const ARM_BIT_UNPACK_OPCODE: u32 = 0xEF00_0010;
pub(super) const ARM_CUSTOM_HALT_OPCODE: u32 = 0xEF00_0027;
pub(super) const ARM_CPU_SET_OPCODE: u32 = 0xEF00_000B;
pub(super) const ARM_DIV_OPCODE: u32 = 0xEF00_0006;
pub(super) const ARM_CONDITIONAL_GBA_DIV_OPCODE: u32 = 0x1F06_0000;
pub(super) const ARM_DIFF_8BIT_UNFILTER_WRAM_OPCODE: u32 = 0xEF00_0016;
pub(super) const ARM_DIFF_16BIT_UNFILTER_OPCODE: u32 = 0xEF00_0018;
pub(super) const ARM_HUFF_UNCOMP_OPCODE: u32 = 0xEF00_0013;
pub(super) const ARM_LZ77_UNCOMP_WRAM_OPCODE: u32 = 0xEF00_0011;
pub(super) const ARM_MIDI_KEY_2_FREQ_OPCODE: u32 = 0xEF00_001F;
pub(super) const ARM_MULTI_BOOT_OPCODE: u32 = 0xEF00_0025;
pub(super) const ARM_OBJ_AFFINE_SET_OPCODE: u32 = 0xEF00_000F;
pub(super) const ARM_ARC_TAN2_OPCODE: u32 = 0xEF00_000A;
pub(super) const ARM_RL_UNCOMP_WRAM_OPCODE: u32 = 0xEF00_0014;
pub(super) const ARM_SOUND_BIAS_OPCODE: u32 = 0xEF00_0019;
pub(super) const ARM_SOUND_DRIVER_GET_JUMP_LIST_OPCODE: u32 = 0xEF00_002A;
pub(super) const ARM_SOUND_DRIVER_INIT_OPCODE: u32 = 0xEF00_001A;
pub(super) const ARM_STOP_OPCODE: u32 = 0xEF00_0003;
pub(super) const ARM_SQRT_OPCODE: u32 = 0xEF00_0008;
pub(super) const THUMB_REGISTER_RAM_RESET_OPCODE: u16 = 0xDF01;
pub(super) const THUMB_SOFT_RESET_OPCODE: u16 = 0xDF00;
pub(super) const THUMB_HALT_OPCODE: u16 = 0xDF02;
pub(super) const THUMB_ARC_TAN_OPCODE: u16 = 0xDF09;
pub(super) const THUMB_BIT_UNPACK_OPCODE: u16 = 0xDF10;
pub(super) const THUMB_CUSTOM_HALT_OPCODE: u16 = 0xDF27;
pub(super) const THUMB_CPU_SET_OPCODE: u16 = 0xDF0B;
pub(super) const THUMB_CPU_FAST_SET_OPCODE: u16 = 0xDF0C;
pub(super) const THUMB_DIV_ARM_OPCODE: u16 = 0xDF07;
pub(super) const THUMB_DIFF_8BIT_UNFILTER_VRAM_OPCODE: u16 = 0xDF17;
pub(super) const THUMB_GET_BIOS_CHECKSUM_OPCODE: u16 = 0xDF0D;
pub(super) const THUMB_HUFF_UNCOMP_OPCODE: u16 = 0xDF13;
pub(super) const THUMB_INTR_WAIT_OPCODE: u16 = 0xDF04;
pub(super) const THUMB_LZ77_UNCOMP_VRAM_OPCODE: u16 = 0xDF12;
pub(super) const THUMB_MIDI_KEY_2_FREQ_OPCODE: u16 = 0xDF1F;
pub(super) const THUMB_RL_UNCOMP_VRAM_OPCODE: u16 = 0xDF15;
pub(super) const THUMB_SOUND_BIAS_OPCODE: u16 = 0xDF19;
pub(super) const THUMB_SOUND_DRIVER_MAIN_OPCODE: u16 = 0xDF1C;
pub(super) const THUMB_STOP_OPCODE: u16 = 0xDF03;
pub(super) const THUMB_HARD_RESET_OPCODE: u16 = 0xDF26;
pub(super) const THUMB_VBLANK_INTR_WAIT_OPCODE: u16 = 0xDF05;
pub(super) const ARM_FALLTHROUGH_MOV_R1_OPCODE: u32 = 0xE3A0_1007;
pub(super) const ARM_FALLTHROUGH_MOV_R4_OPCODE: u32 = 0xE3A0_4009;
pub(super) const THUMB_FALLTHROUGH_MOVS_R1_OPCODE: u16 = 0x2105;
pub(super) const THUMB_FALLTHROUGH_MOVS_R4_OPCODE: u16 = 0x2406;
pub(super) const GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS: u32 = 0x03FF_FFF8;

pub(super) fn read_word(
    machine: &mut GbaMachine,
    address: u32,
) -> u32 {
    machine
        .memory_map
        .load(address, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap()
}

pub(super) fn read_halfword(
    machine: &mut GbaMachine,
    address: u32,
) -> u16 {
    machine
        .memory_map
        .load(address, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap() as u16
}

pub(super) fn midi_key_2_freq_expected(
    key: u32,
    pitch: u32,
    fractional_key: u32,
) -> u32 {
    let exponent = (180.0_f32 - pitch as f32 - (fractional_key as f32 / 256.0_f32)) / 12.0_f32;
    (key as f32 / exponent.exp2()) as u32
}
