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
pub(crate) enum GbaMachineArm7tdmiAccessRegion {
    ZeroWait,
    Ewram,
    PaletteOrVram,
    GamePak(GbaGamePakWaitstateSlot),
    Sram,
}

impl GbaMachineArm7tdmiAccessRegion {
    pub(crate) const fn from_address(address: u32) -> Self {
        match region_index_for_address(address) {
            0x2 => Self::Ewram,
            0x5 | 0x6 => Self::PaletteOrVram,
            0x8 | 0x9 => Self::GamePak(GbaGamePakWaitstateSlot::WaitState0),
            0xA | 0xB => Self::GamePak(GbaGamePakWaitstateSlot::WaitState1),
            0xC | 0xD => Self::GamePak(GbaGamePakWaitstateSlot::WaitState2),
            0xE | 0xF => Self::Sram,
            _ => Self::ZeroWait,
        }
    }

    pub(crate) const fn game_pak_waitstate_slot(self) -> Option<GbaGamePakWaitstateSlot> {
        match self {
            Self::GamePak(slot) => Some(slot),
            _ => None,
        }
    }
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
    access_cycle_count_for_region(
        timing_surface,
        GbaMachineArm7tdmiAccessRegion::from_address(address),
        access_width,
        access_source,
        access_kind,
    )
}

pub(crate) fn access_cycle_count_for_region(
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    access_region: GbaMachineArm7tdmiAccessRegion,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_source: GbaMachineArm7tdmiAccessSource,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    base_access_cycle_count(access_source) + waitstate_cycle_count_for_region(timing_surface, access_region, access_width, access_kind)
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
    instruction_fetch_access_cycle_count_for_region(
        timing_surface,
        GbaMachineArm7tdmiAccessRegion::from_address(address),
        access_width,
        access_kind,
    )
}

pub(super) fn instruction_fetch_access_cycle_count_for_region(
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    access_region: GbaMachineArm7tdmiAccessRegion,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    access_cycle_count_for_region(
        timing_surface,
        access_region,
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
    instruction_fetch_waitstate_cycle_count_for_region(
        timing_surface,
        GbaMachineArm7tdmiAccessRegion::from_address(address),
        access_width,
        access_kind,
    )
}

pub(super) fn instruction_fetch_waitstate_cycle_count_for_region(
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    access_region: GbaMachineArm7tdmiAccessRegion,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    instruction_fetch_access_cycle_count_for_region(timing_surface, access_region, access_width, access_kind)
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
    GbaMachineArm7tdmiAccessRegion::from_address(address).game_pak_waitstate_slot()
}

pub(super) const fn region_index_for_address(address: u32) -> u8 {
    ((address >> 24) & 0xF) as u8
}

fn waitstate_cycle_count_for_region(
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    access_region: GbaMachineArm7tdmiAccessRegion,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    let waitstate_control = timing_surface.waitstate_control();
    let sequential = access_kind == GbaMachineArm7tdmiAccessKind::Sequential;

    match access_region {
        GbaMachineArm7tdmiAccessRegion::ZeroWait => 0,
        GbaMachineArm7tdmiAccessRegion::Ewram => {
            if access_width == Arm7tdmiMemoryAccessWidth::Word {
                u32::from(timing_surface.ewram_word_waitstate_cycles())
            } else {
                u32::from(timing_surface.ewram_halfword_waitstate_cycles())
            }
        }
        GbaMachineArm7tdmiAccessRegion::PaletteOrVram => {
            if access_width == Arm7tdmiMemoryAccessWidth::Word {
                1
            } else {
                0
            }
        }
        GbaMachineArm7tdmiAccessRegion::GamePak(slot) => game_pak_waitstate_cycle_count(waitstate_control, slot, access_width, sequential),
        GbaMachineArm7tdmiAccessRegion::Sram => {
            if access_width == Arm7tdmiMemoryAccessWidth::Word {
                u32::from(waitstate_control.sram_word_cycles())
            } else {
                u32::from(waitstate_control.sram_halfword_cycles())
            }
        }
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
