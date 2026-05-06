use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_io::{GbaGamePakWaitstateSlot, GbaIoRegisterBank, GbaWaitstateControl};

const ACCESS_KIND_COUNT: usize = 2;
const ACCESS_REGION_COUNT: usize = 7;
const ACCESS_SOURCE_COUNT: usize = 3;
const ACCESS_WIDTH_COUNT: usize = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub(crate) enum GbaMachineArm7tdmiAccessKind {
    NonSequential = 0,
    Sequential = 1,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub(crate) enum GbaMachineArm7tdmiAccessSource {
    InstructionFetch = 0,
    DataLoad = 1,
    DataStore = 2,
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

    pub(crate) const fn allows_game_pak_prefetch_overlap(self) -> bool {
        !matches!(self, Self::GamePak(_) | Self::Sram)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiTimingSurface {
    access_cycle_counts: [[[[u8; ACCESS_KIND_COUNT]; ACCESS_WIDTH_COUNT]; ACCESS_REGION_COUNT]; ACCESS_SOURCE_COUNT],
    instruction_fetch_waitstate_cycle_counts: [[[u8; ACCESS_KIND_COUNT]; ACCESS_WIDTH_COUNT]; ACCESS_REGION_COUNT],
    waitstate_control: GbaWaitstateControl,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiInstructionFetchCycleCounts {
    nonsequential: u32,
    sequential: u32,
}

impl GbaMachineArm7tdmiInstructionFetchCycleCounts {
    pub(crate) const fn nonsequential(self) -> u32 {
        self.nonsequential
    }

    pub(crate) const fn sequential(self) -> u32 {
        self.sequential
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiInstructionFetchTimingPlan {
    access_region: GbaMachineArm7tdmiAccessRegion,
    access_region_index: usize,
    instruction_fetch_halfword_count: u8,
    instruction_width_bytes: u32,
    access_width_index: usize,
}

impl GbaMachineArm7tdmiInstructionFetchTimingPlan {
    pub(crate) const fn new(
        access_region: GbaMachineArm7tdmiAccessRegion,
        execution_mode: ArmExecutionMode,
    ) -> Self {
        let access_width = instruction_fetch_access_width(execution_mode);
        Self {
            access_region,
            access_region_index: access_region_index(access_region),
            instruction_fetch_halfword_count: instruction_fetch_halfword_count(execution_mode),
            instruction_width_bytes: execution_mode.instruction_width_bytes(),
            access_width_index: access_width_index(access_width),
        }
    }

    pub(crate) const fn access_region(self) -> GbaMachineArm7tdmiAccessRegion {
        self.access_region
    }

    pub(crate) const fn access_width(self) -> Arm7tdmiMemoryAccessWidth {
        access_width_for_index(self.access_width_index)
    }

    pub(crate) const fn instruction_fetch_halfword_count(self) -> u8 {
        self.instruction_fetch_halfword_count
    }

    pub(crate) const fn instruction_width_bytes(self) -> u32 {
        self.instruction_width_bytes
    }

    pub(crate) const fn with_access_width(
        self,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Self {
        Self {
            access_width_index: access_width_index(access_width),
            ..self
        }
    }
}

impl GbaMachineArm7tdmiTimingSurface {
    pub(crate) fn from_register_bank(register_bank: &GbaIoRegisterBank) -> Self {
        let ewram_halfword_waitstate_cycles = register_bank.ewram_halfword_waitstate_cycles();
        Self {
            access_cycle_counts: build_access_cycle_counts(register_bank.waitstate_control_register(), ewram_halfword_waitstate_cycles),
            instruction_fetch_waitstate_cycle_counts: build_instruction_fetch_waitstate_cycle_counts(
                register_bank.waitstate_control_register(),
                ewram_halfword_waitstate_cycles,
            ),
            waitstate_control: register_bank.waitstate_control_register(),
        }
    }

    pub(crate) const fn game_pak_prefetch_enabled(self) -> bool {
        self.waitstate_control.game_pak_prefetch_enabled()
    }

    pub(crate) const fn waitstate_control(self) -> GbaWaitstateControl {
        self.waitstate_control
    }

    fn access_cycle_count(
        self,
        access_region: GbaMachineArm7tdmiAccessRegion,
        access_width: Arm7tdmiMemoryAccessWidth,
        access_source: GbaMachineArm7tdmiAccessSource,
        access_kind: GbaMachineArm7tdmiAccessKind,
    ) -> u32 {
        self.access_cycle_counts[access_source_index(access_source)][access_region_index(access_region)][access_width_index(access_width)]
            [access_kind_index(access_kind)] as u32
    }

    fn instruction_fetch_waitstate_cycle_count(
        self,
        access_region: GbaMachineArm7tdmiAccessRegion,
        access_width: Arm7tdmiMemoryAccessWidth,
        access_kind: GbaMachineArm7tdmiAccessKind,
    ) -> u32 {
        self.instruction_fetch_waitstate_cycle_counts[access_region_index(access_region)][access_width_index(access_width)][access_kind_index(access_kind)]
            as u32
    }

    fn instruction_fetch_access_cycle_count(
        self,
        access_region: GbaMachineArm7tdmiAccessRegion,
        access_width: Arm7tdmiMemoryAccessWidth,
        access_kind: GbaMachineArm7tdmiAccessKind,
    ) -> u32 {
        self.access_cycle_counts[GbaMachineArm7tdmiAccessSource::InstructionFetch as usize][access_region_index(access_region)]
            [access_width_index(access_width)][access_kind_index(access_kind)] as u32
    }

    pub(crate) fn instruction_fetch_cycle_counts(
        self,
        timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    ) -> GbaMachineArm7tdmiInstructionFetchCycleCounts {
        let access_cycle_counts = self.access_cycle_counts[GbaMachineArm7tdmiAccessSource::InstructionFetch as usize][timing_plan.access_region_index]
            [timing_plan.access_width_index];
        GbaMachineArm7tdmiInstructionFetchCycleCounts {
            nonsequential: access_cycle_counts[GbaMachineArm7tdmiAccessKind::NonSequential as usize] as u32,
            sequential: access_cycle_counts[GbaMachineArm7tdmiAccessKind::Sequential as usize] as u32,
        }
    }

    pub(crate) fn instruction_fetch_waitstate_cycle_count_for_plan(
        self,
        timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        access_kind: GbaMachineArm7tdmiAccessKind,
    ) -> u32 {
        self.instruction_fetch_waitstate_cycle_counts[timing_plan.access_region_index][timing_plan.access_width_index][access_kind_index(access_kind)] as u32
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
    timing_surface.access_cycle_count(access_region, access_width, access_source, access_kind)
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
    instruction_fetch_access_cycle_count_for_region(timing_surface, GbaMachineArm7tdmiAccessRegion::from_address(address), access_width, access_kind)
}

pub(super) fn instruction_fetch_access_cycle_count_for_region(
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    access_region: GbaMachineArm7tdmiAccessRegion,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    timing_surface.instruction_fetch_access_cycle_count(access_region, access_width, access_kind)
}

#[cfg(test)]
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

pub(super) fn instruction_fetch_waitstate_cycle_count_for_region(
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    access_region: GbaMachineArm7tdmiAccessRegion,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    timing_surface.instruction_fetch_waitstate_cycle_count(access_region, access_width, access_kind)
}

#[cfg(test)]
pub(super) fn instruction_fetch_waitstate_cycle_count_for_register_bank(
    register_bank: &GbaIoRegisterBank,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    instruction_fetch_waitstate_cycle_count_for_region(
        GbaMachineArm7tdmiTimingSurface::from_register_bank(register_bank),
        GbaMachineArm7tdmiAccessRegion::from_address(address),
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

pub(super) const fn region_index_for_address(address: u32) -> u8 {
    ((address >> 24) & 0xF) as u8
}

fn build_access_cycle_counts(
    waitstate_control: GbaWaitstateControl,
    ewram_halfword_waitstate_cycles: u8,
) -> [[[[u8; ACCESS_KIND_COUNT]; ACCESS_WIDTH_COUNT]; ACCESS_REGION_COUNT]; ACCESS_SOURCE_COUNT] {
    let mut access_cycle_counts = [[[[0; ACCESS_KIND_COUNT]; ACCESS_WIDTH_COUNT]; ACCESS_REGION_COUNT]; ACCESS_SOURCE_COUNT];
    let mut access_source_index = 0;
    while access_source_index < ACCESS_SOURCE_COUNT {
        let access_source = access_source_for_index(access_source_index);
        let mut access_region_index = 0;
        while access_region_index < ACCESS_REGION_COUNT {
            let access_region = access_region_for_index(access_region_index);
            let mut access_width_index = 0;
            while access_width_index < ACCESS_WIDTH_COUNT {
                let access_width = access_width_for_index(access_width_index);
                let mut access_kind_index = 0;
                while access_kind_index < ACCESS_KIND_COUNT {
                    let access_kind = access_kind_for_index(access_kind_index);
                    access_cycle_counts[access_source_index][access_region_index][access_width_index][access_kind_index] =
                        (base_access_cycle_count(access_source).saturating_add(waitstate_cycle_count_for_region_parts(
                            waitstate_control,
                            ewram_halfword_waitstate_cycles,
                            access_region,
                            access_width,
                            access_kind,
                        ))) as u8;
                    access_kind_index += 1;
                }
                access_width_index += 1;
            }
            access_region_index += 1;
        }
        access_source_index += 1;
    }

    access_cycle_counts
}

fn build_instruction_fetch_waitstate_cycle_counts(
    waitstate_control: GbaWaitstateControl,
    ewram_halfword_waitstate_cycles: u8,
) -> [[[u8; ACCESS_KIND_COUNT]; ACCESS_WIDTH_COUNT]; ACCESS_REGION_COUNT] {
    let mut instruction_fetch_waitstate_cycle_counts = [[[0; ACCESS_KIND_COUNT]; ACCESS_WIDTH_COUNT]; ACCESS_REGION_COUNT];
    let mut access_region_index = 0;
    while access_region_index < ACCESS_REGION_COUNT {
        let access_region = access_region_for_index(access_region_index);
        let mut access_width_index = 0;
        while access_width_index < ACCESS_WIDTH_COUNT {
            let access_width = access_width_for_index(access_width_index);
            let mut access_kind_index = 0;
            while access_kind_index < ACCESS_KIND_COUNT {
                let access_kind = access_kind_for_index(access_kind_index);
                instruction_fetch_waitstate_cycle_counts[access_region_index][access_width_index][access_kind_index] =
                    waitstate_cycle_count_for_region_parts(waitstate_control, ewram_halfword_waitstate_cycles, access_region, access_width, access_kind) as u8;
                access_kind_index += 1;
            }
            access_width_index += 1;
        }
        access_region_index += 1;
    }

    instruction_fetch_waitstate_cycle_counts
}

fn waitstate_cycle_count_for_region_parts(
    waitstate_control: GbaWaitstateControl,
    ewram_halfword_waitstate_cycles: u8,
    access_region: GbaMachineArm7tdmiAccessRegion,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    let sequential = access_kind == GbaMachineArm7tdmiAccessKind::Sequential;

    match access_region {
        GbaMachineArm7tdmiAccessRegion::ZeroWait => 0,
        GbaMachineArm7tdmiAccessRegion::Ewram => {
            if access_width == Arm7tdmiMemoryAccessWidth::Word {
                ewram_halfword_waitstate_cycles
                    .saturating_mul(2)
                    .saturating_add(1) as u32
            } else {
                ewram_halfword_waitstate_cycles as u32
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
                waitstate_control.sram_word_cycles() as u32
            } else {
                waitstate_control.sram_halfword_cycles() as u32
            }
        }
    }
}

const fn access_kind_index(access_kind: GbaMachineArm7tdmiAccessKind) -> usize {
    access_kind as usize
}

const fn access_kind_for_index(index: usize) -> GbaMachineArm7tdmiAccessKind {
    match index {
        0 => GbaMachineArm7tdmiAccessKind::NonSequential,
        1 => GbaMachineArm7tdmiAccessKind::Sequential,
        _ => panic!("invalid ARM7TDMI access-kind table index"),
    }
}

const fn access_region_index(access_region: GbaMachineArm7tdmiAccessRegion) -> usize {
    match access_region {
        GbaMachineArm7tdmiAccessRegion::ZeroWait => 0,
        GbaMachineArm7tdmiAccessRegion::Ewram => 1,
        GbaMachineArm7tdmiAccessRegion::PaletteOrVram => 2,
        GbaMachineArm7tdmiAccessRegion::GamePak(GbaGamePakWaitstateSlot::WaitState0) => 3,
        GbaMachineArm7tdmiAccessRegion::GamePak(GbaGamePakWaitstateSlot::WaitState1) => 4,
        GbaMachineArm7tdmiAccessRegion::GamePak(GbaGamePakWaitstateSlot::WaitState2) => 5,
        GbaMachineArm7tdmiAccessRegion::Sram => 6,
    }
}

const fn access_region_for_index(index: usize) -> GbaMachineArm7tdmiAccessRegion {
    match index {
        0 => GbaMachineArm7tdmiAccessRegion::ZeroWait,
        1 => GbaMachineArm7tdmiAccessRegion::Ewram,
        2 => GbaMachineArm7tdmiAccessRegion::PaletteOrVram,
        3 => GbaMachineArm7tdmiAccessRegion::GamePak(GbaGamePakWaitstateSlot::WaitState0),
        4 => GbaMachineArm7tdmiAccessRegion::GamePak(GbaGamePakWaitstateSlot::WaitState1),
        5 => GbaMachineArm7tdmiAccessRegion::GamePak(GbaGamePakWaitstateSlot::WaitState2),
        6 => GbaMachineArm7tdmiAccessRegion::Sram,
        _ => panic!("invalid ARM7TDMI access-region table index"),
    }
}

const fn access_source_index(access_source: GbaMachineArm7tdmiAccessSource) -> usize {
    access_source as usize
}

const fn access_source_for_index(index: usize) -> GbaMachineArm7tdmiAccessSource {
    match index {
        0 => GbaMachineArm7tdmiAccessSource::InstructionFetch,
        1 => GbaMachineArm7tdmiAccessSource::DataLoad,
        2 => GbaMachineArm7tdmiAccessSource::DataStore,
        _ => panic!("invalid ARM7TDMI access-source table index"),
    }
}

const fn access_width_index(access_width: Arm7tdmiMemoryAccessWidth) -> usize {
    match access_width {
        Arm7tdmiMemoryAccessWidth::Byte => 0,
        Arm7tdmiMemoryAccessWidth::Halfword => 1,
        Arm7tdmiMemoryAccessWidth::Word => 2,
    }
}

const fn access_width_for_index(index: usize) -> Arm7tdmiMemoryAccessWidth {
    match index {
        0 => Arm7tdmiMemoryAccessWidth::Byte,
        1 => Arm7tdmiMemoryAccessWidth::Halfword,
        2 => Arm7tdmiMemoryAccessWidth::Word,
        _ => panic!("invalid ARM7TDMI access-width table index"),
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
