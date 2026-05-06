#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Arm7tdmiBlockLaneSelector {
    ArmEwram,
    ArmIwram,
    ArmRom,
    ThumbEwram,
    ThumbIwram,
    ThumbRom,
}

impl Default for Arm7tdmiBlockLaneSelector {
    fn default() -> Self {
        Self::ArmRom
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Arm7tdmiBlockExecutionRegionProof {
    lane_selector: Arm7tdmiBlockLaneSelector,
    local_address_range: Arm7tdmiBlockLocalAddressRange,
    generation_stamp: u32,
    flags: Arm7tdmiBlockExecutionRegionFlags,
}

impl Default for Arm7tdmiBlockExecutionRegionProof {
    fn default() -> Self {
        Self {
            lane_selector: Arm7tdmiBlockLaneSelector::default(),
            local_address_range: Arm7tdmiBlockLocalAddressRange::default(),
            generation_stamp: 0,
            flags: Arm7tdmiBlockExecutionRegionFlags::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Arm7tdmiBlockLocalAddressRange {
    start_address: u32,
    byte_count: u32,
}

impl Default for Arm7tdmiBlockLocalAddressRange {
    fn default() -> Self {
        Self {
            start_address: 0,
            byte_count: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Arm7tdmiBlockExecutionRegionFlags {
    direct_instruction_fetch: bool,
    side_effect_free_instruction_fetch: bool,
    invalidated_by_work_ram_write: bool,
    waitstate_sensitive: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Arm7tdmiWorkRamCodeGenerationStamp {
    arm_generation: u32,
    thumb_generation: u32,
}

impl Arm7tdmiWorkRamCodeGenerationStamp {
    pub(super) const fn new(
        arm_generation: u32,
        thumb_generation: u32,
    ) -> Self {
        Self {
            arm_generation,
            thumb_generation,
        }
    }

    #[cfg(test)]
    pub(crate) const fn arm_generation(self) -> u32 {
        self.arm_generation
    }

    #[cfg(test)]
    pub(crate) const fn thumb_generation(self) -> u32 {
        self.thumb_generation
    }
}

impl Arm7tdmiBlockExecutionRegionProof {
    pub(super) fn new(
        lane_selector: Arm7tdmiBlockLaneSelector,
        local_start_address: u32,
        byte_count: u32,
        generation_stamp: u32,
    ) -> Self {
        Self {
            lane_selector,
            local_address_range: Arm7tdmiBlockLocalAddressRange::new(local_start_address, byte_count),
            generation_stamp,
            flags: Arm7tdmiBlockExecutionRegionFlags::for_lane_selector(lane_selector),
        }
    }

    pub(super) const fn generation_stamp(self) -> u32 {
        self.generation_stamp
    }

    pub(super) const fn lane_selector(self) -> Arm7tdmiBlockLaneSelector {
        self.lane_selector
    }

    pub(super) const fn local_start_address(self) -> u32 {
        self.local_address_range.start_address()
    }

    #[cfg(test)]
    pub(crate) const fn local_address_range(self) -> Arm7tdmiBlockLocalAddressRange {
        self.local_address_range
    }

    #[cfg(test)]
    pub(crate) const fn flags(self) -> Arm7tdmiBlockExecutionRegionFlags {
        self.flags
    }
}

impl Arm7tdmiBlockLocalAddressRange {
    pub(super) const fn new(
        start_address: u32,
        byte_count: u32,
    ) -> Self {
        Self { start_address, byte_count }
    }

    pub(super) const fn start_address(self) -> u32 {
        self.start_address
    }

    #[cfg(test)]
    pub(super) const fn byte_count(self) -> u32 {
        self.byte_count
    }
}

impl Arm7tdmiBlockExecutionRegionFlags {
    const fn for_lane_selector(lane_selector: Arm7tdmiBlockLaneSelector) -> Self {
        Self {
            direct_instruction_fetch: true,
            side_effect_free_instruction_fetch: true,
            invalidated_by_work_ram_write: lane_selector.is_work_ram(),
            waitstate_sensitive: lane_selector.is_rom(),
        }
    }

    #[cfg(test)]
    pub(crate) const fn direct_instruction_fetch(self) -> bool {
        self.direct_instruction_fetch
    }

    #[cfg(test)]
    pub(crate) const fn side_effect_free_instruction_fetch(self) -> bool {
        self.side_effect_free_instruction_fetch
    }

    #[cfg(test)]
    pub(crate) const fn invalidated_by_work_ram_write(self) -> bool {
        self.invalidated_by_work_ram_write
    }

    #[cfg(test)]
    pub(crate) const fn waitstate_sensitive(self) -> bool {
        self.waitstate_sensitive
    }
}

impl Arm7tdmiBlockLaneSelector {
    pub(super) const fn is_rom(self) -> bool {
        matches!(self, Self::ArmRom | Self::ThumbRom)
    }

    pub(super) const fn is_work_ram(self) -> bool {
        matches!(self, Self::ArmEwram | Self::ArmIwram | Self::ThumbEwram | Self::ThumbIwram)
    }
}
