use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_io::{GbaGamePakWaitstateSlot, GbaIoRegisterBank, GbaWaitstateControl};

pub(super) const GBA_GAME_PAK_START_ADDRESS: u32 = 0x0800_0000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiAccessKind {
    NonSequential,
    Sequential,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiAccessSource {
    InstructionFetch,
    DataLoad,
    DataStore,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiTimingSurface {
    ewram_halfword_waitstate_cycles: u8,
    waitstate_control: GbaWaitstateControl,
}

impl GbaMachineArm7tdmiTimingSurface {
    pub(crate) fn from_register_bank(register_bank: &GbaIoRegisterBank) -> Self {
        Self {
            ewram_halfword_waitstate_cycles: register_bank.ewram_halfword_waitstate_cycles(),
            waitstate_control: register_bank.waitstate_control_register(),
        }
    }

    pub(crate) const fn game_pak_prefetch_enabled(self) -> bool {
        self.waitstate_control.game_pak_prefetch_enabled()
    }

    pub(crate) const fn waitstate_control(self) -> GbaWaitstateControl {
        self.waitstate_control
    }

    pub(crate) const fn ewram_halfword_waitstate_cycles(self) -> u8 {
        self.ewram_halfword_waitstate_cycles
    }

    pub(crate) const fn ewram_word_waitstate_cycles(self) -> u8 {
        self.ewram_halfword_waitstate_cycles
            .saturating_mul(2)
            .saturating_add(1)
    }
}

pub(crate) fn access_cycle_count(
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_source: GbaMachineArm7tdmiAccessSource,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    base_access_cycle_count(access_source) + waitstate_cycle_count(timing_surface, address, access_width, access_kind)
}

pub(crate) fn access_cycle_count_for_register_bank(
    register_bank: &GbaIoRegisterBank,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_source: GbaMachineArm7tdmiAccessSource,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    access_cycle_count(
        GbaMachineArm7tdmiTimingSurface::from_register_bank(register_bank),
        address,
        access_width,
        access_source,
        access_kind,
    )
}

pub(super) const fn base_access_cycle_count(access_source: GbaMachineArm7tdmiAccessSource) -> u32 {
    match access_source {
        GbaMachineArm7tdmiAccessSource::InstructionFetch => 1,
        GbaMachineArm7tdmiAccessSource::DataLoad => 2,
        GbaMachineArm7tdmiAccessSource::DataStore => 1,
    }
}

pub(super) fn instruction_fetch_access_cycle_count(
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    access_cycle_count(
        timing_surface,
        address,
        access_width,
        GbaMachineArm7tdmiAccessSource::InstructionFetch,
        access_kind,
    )
}

pub(super) fn instruction_fetch_access_cycle_count_for_register_bank(
    register_bank: &GbaIoRegisterBank,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    instruction_fetch_access_cycle_count(
        GbaMachineArm7tdmiTimingSurface::from_register_bank(register_bank),
        address,
        access_width,
        access_kind,
    )
}

pub(super) fn instruction_fetch_waitstate_cycle_count(
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    instruction_fetch_access_cycle_count(timing_surface, address, access_width, access_kind)
        - base_access_cycle_count(GbaMachineArm7tdmiAccessSource::InstructionFetch)
}

pub(super) fn instruction_fetch_waitstate_cycle_count_for_register_bank(
    register_bank: &GbaIoRegisterBank,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    instruction_fetch_waitstate_cycle_count(
        GbaMachineArm7tdmiTimingSurface::from_register_bank(register_bank),
        address,
        access_width,
        access_kind,
    )
}

pub(super) const fn instruction_fetch_access_width(execution_mode: ArmExecutionMode) -> Arm7tdmiMemoryAccessWidth {
    match execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    }
}

pub(super) const fn instruction_fetch_halfword_count(execution_mode: ArmExecutionMode) -> u8 {
    match execution_mode {
        ArmExecutionMode::Arm => 2,
        ArmExecutionMode::Thumb => 1,
    }
}

pub(super) const fn game_pak_prefetch_capacity_halfword_count() -> u8 {
    8
}

pub(super) const fn game_pak_waitstate_slot_for_address(address: u32) -> Option<GbaGamePakWaitstateSlot> {
    match region_index_for_address(address) {
        0x8 | 0x9 => Some(GbaGamePakWaitstateSlot::WaitState0),
        0xA | 0xB => Some(GbaGamePakWaitstateSlot::WaitState1),
        0xC | 0xD => Some(GbaGamePakWaitstateSlot::WaitState2),
        _ => None,
    }
}

pub(super) const fn region_index_for_address(address: u32) -> u8 {
    ((address >> 24) & 0xF) as u8
}

fn waitstate_cycle_count(
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    let waitstate_control = timing_surface.waitstate_control();
    let sequential = access_kind == GbaMachineArm7tdmiAccessKind::Sequential;

    match region_index_for_address(address) {
        0x0 => 0,
        0x2 => {
            if access_width == Arm7tdmiMemoryAccessWidth::Word {
                u32::from(timing_surface.ewram_word_waitstate_cycles())
            } else {
                u32::from(timing_surface.ewram_halfword_waitstate_cycles())
            }
        }
        0x3 | 0x4 => 0,
        0x5 | 0x6 => {
            if access_width == Arm7tdmiMemoryAccessWidth::Word {
                1
            } else {
                0
            }
        }
        0x7 => 0,
        0x8 | 0x9 => game_pak_waitstate_cycle_count(waitstate_control, GbaGamePakWaitstateSlot::WaitState0, access_width, sequential),
        0xA | 0xB => game_pak_waitstate_cycle_count(waitstate_control, GbaGamePakWaitstateSlot::WaitState1, access_width, sequential),
        0xC | 0xD => game_pak_waitstate_cycle_count(waitstate_control, GbaGamePakWaitstateSlot::WaitState2, access_width, sequential),
        0xE | 0xF => {
            if access_width == Arm7tdmiMemoryAccessWidth::Word {
                u32::from(waitstate_control.sram_word_cycles())
            } else {
                u32::from(waitstate_control.sram_halfword_cycles())
            }
        }
        _ => 0,
    }
}

fn game_pak_waitstate_cycle_count(
    waitstate_control: GbaWaitstateControl,
    slot: GbaGamePakWaitstateSlot,
    access_width: Arm7tdmiMemoryAccessWidth,
    sequential: bool,
) -> u32 {
    if access_width == Arm7tdmiMemoryAccessWidth::Word {
        u32::from(waitstate_control.rom_word_cycles(slot, sequential))
    } else {
        u32::from(waitstate_control.rom_halfword_cycles(slot, sequential))
    }
}
