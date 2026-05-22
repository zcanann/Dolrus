use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_memory::{GbaMemoryMapDirectSafeLoadSurface, GbaMemoryMapDirectSafeStoreSurface};

use super::GbaMachine;
use super::arm7tdmi_block_execution_region::Arm7tdmiWorkRamCodeGenerationStamp;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineExecutionRegionKind {
    Ewram,
    GamePakEeprom,
    GamePakSave,
    Io,
    Iwram,
    Oam,
    Palette,
    Rom,
    Vram,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineDirectSafeLoadProof {
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    region_kind: GbaMachineExecutionRegionKind,
    facts: GbaMachineDirectSafeRegionFacts,
    surface: GbaMemoryMapDirectSafeLoadSurface,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineDirectSafeStoreProof {
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    region_kind: GbaMachineExecutionRegionKind,
    facts: GbaMachineDirectSafeRegionFacts,
    surface: GbaMemoryMapDirectSafeStoreSurface,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineDirectSafeRegionFacts {
    flags: GbaMachineDirectSafeRegionFlags,
    code_generation_stamp: Option<Arm7tdmiWorkRamCodeGenerationStamp>,
    timing_generation: u32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineDirectSafeRegionFlags {
    direct_read: bool,
    direct_write: bool,
    side_effect_free_read: bool,
    side_effect_free_write: bool,
    invalidates_code_on_write: bool,
    timing_sensitive: bool,
}

impl GbaMachineExecutionRegionKind {
    pub(super) const fn is_work_ram(self) -> bool {
        matches!(self, Self::Ewram | Self::Iwram)
    }

    const fn is_waitstate_sensitive(self) -> bool {
        matches!(self, Self::Ewram | Self::GamePakEeprom | Self::GamePakSave | Self::Rom)
    }
}

impl GbaMachineDirectSafeLoadProof {
    const fn new(
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        facts: GbaMachineDirectSafeRegionFacts,
        surface: GbaMemoryMapDirectSafeLoadSurface,
    ) -> Self {
        Self {
            address,
            access_width,
            region_kind: direct_safe_load_surface_region_kind(surface),
            facts,
            surface,
        }
    }

    pub(super) const fn address(&self) -> u32 {
        self.address
    }

    pub(super) const fn access_width(&self) -> Arm7tdmiMemoryAccessWidth {
        self.access_width
    }

    pub(super) const fn region_kind(&self) -> GbaMachineExecutionRegionKind {
        self.region_kind
    }

    #[cfg(test)]
    pub(super) const fn facts(&self) -> GbaMachineDirectSafeRegionFacts {
        self.facts
    }

    pub(super) const fn load_surface(&self) -> GbaMemoryMapDirectSafeLoadSurface {
        self.surface
    }
}

impl GbaMachineDirectSafeStoreProof {
    const fn new(
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        facts: GbaMachineDirectSafeRegionFacts,
        surface: GbaMemoryMapDirectSafeStoreSurface,
    ) -> Self {
        Self {
            address,
            access_width,
            region_kind: direct_safe_store_surface_region_kind(surface),
            facts,
            surface,
        }
    }

    pub(super) const fn address(&self) -> u32 {
        self.address
    }

    pub(super) const fn access_width(&self) -> Arm7tdmiMemoryAccessWidth {
        self.access_width
    }

    #[cfg(test)]
    pub(super) const fn facts(&self) -> GbaMachineDirectSafeRegionFacts {
        self.facts
    }

    pub(super) const fn store_surface(&self) -> GbaMemoryMapDirectSafeStoreSurface {
        self.surface
    }
}

impl GbaMachineDirectSafeRegionFacts {
    fn load(
        region_kind: GbaMachineExecutionRegionKind,
        code_generation_stamp: Option<Arm7tdmiWorkRamCodeGenerationStamp>,
        timing_generation: u32,
    ) -> Self {
        Self {
            flags: GbaMachineDirectSafeRegionFlags::load(region_kind),
            code_generation_stamp,
            timing_generation,
        }
    }

    fn store(
        region_kind: GbaMachineExecutionRegionKind,
        code_generation_stamp: Option<Arm7tdmiWorkRamCodeGenerationStamp>,
        timing_generation: u32,
    ) -> Self {
        Self {
            flags: GbaMachineDirectSafeRegionFlags::store(region_kind),
            code_generation_stamp,
            timing_generation,
        }
    }

    fn is_current(
        self,
        current_code_generation_stamp: Option<Arm7tdmiWorkRamCodeGenerationStamp>,
        current_timing_generation: u32,
    ) -> bool {
        self.code_generation_stamp == current_code_generation_stamp && (!self.flags.timing_sensitive || self.timing_generation == current_timing_generation)
    }

    #[cfg(test)]
    pub(crate) const fn flags(self) -> GbaMachineDirectSafeRegionFlags {
        self.flags
    }

    #[cfg(test)]
    pub(crate) const fn code_generation_stamp(self) -> Option<Arm7tdmiWorkRamCodeGenerationStamp> {
        self.code_generation_stamp
    }

    #[cfg(test)]
    pub(crate) const fn timing_generation(self) -> u32 {
        self.timing_generation
    }
}

impl GbaMachineDirectSafeRegionFlags {
    const fn load(region_kind: GbaMachineExecutionRegionKind) -> Self {
        Self {
            direct_read: true,
            direct_write: false,
            side_effect_free_read: true,
            side_effect_free_write: false,
            invalidates_code_on_write: false,
            timing_sensitive: region_kind.is_waitstate_sensitive(),
        }
    }

    const fn store(region_kind: GbaMachineExecutionRegionKind) -> Self {
        Self {
            direct_read: false,
            direct_write: true,
            side_effect_free_read: false,
            side_effect_free_write: true,
            invalidates_code_on_write: region_kind.is_work_ram(),
            timing_sensitive: region_kind.is_waitstate_sensitive(),
        }
    }

    #[cfg(test)]
    pub(crate) const fn direct_read(self) -> bool {
        self.direct_read
    }

    #[cfg(test)]
    pub(crate) const fn direct_write(self) -> bool {
        self.direct_write
    }

    #[cfg(test)]
    pub(crate) const fn side_effect_free_read(self) -> bool {
        self.side_effect_free_read
    }

    #[cfg(test)]
    pub(crate) const fn side_effect_free_write(self) -> bool {
        self.side_effect_free_write
    }

    #[cfg(test)]
    pub(crate) const fn invalidates_code_on_write(self) -> bool {
        self.invalidates_code_on_write
    }

    #[cfg(test)]
    pub(crate) const fn timing_sensitive(self) -> bool {
        self.timing_sensitive
    }
}

impl GbaMachine {
    pub(super) fn prove_direct_safe_load_region(
        &self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<Option<GbaMachineDirectSafeLoadProof>, DolrusError> {
        let Some(surface) = self
            .memory_map
            .direct_safe_load_surface(address, access_width)?
        else {
            return Ok(None);
        };
        let region_kind = direct_safe_load_surface_region_kind(surface);
        let facts = self.direct_safe_load_region_facts(region_kind, address, access_width)?;

        Ok(Some(GbaMachineDirectSafeLoadProof::new(address, access_width, facts, surface)))
    }

    pub(super) fn prove_direct_safe_work_ram_load_region(
        &self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<Option<GbaMachineDirectSafeLoadProof>, DolrusError> {
        let Some(proof) = self.prove_direct_safe_load_region(address, access_width)? else {
            return Ok(None);
        };
        if proof.region_kind().is_work_ram() { Ok(Some(proof)) } else { Ok(None) }
    }

    pub(super) fn direct_safe_load_proof_is_current(
        &self,
        proof: &GbaMachineDirectSafeLoadProof,
    ) -> Result<bool, DolrusError> {
        self.direct_safe_region_facts_are_current(proof.region_kind, proof.address, proof.access_width, proof.facts)
    }

    pub(super) fn direct_safe_store_proof_is_current(
        &self,
        proof: &GbaMachineDirectSafeStoreProof,
    ) -> Result<bool, DolrusError> {
        self.direct_safe_region_facts_are_current(proof.region_kind, proof.address, proof.access_width, proof.facts)
    }

    pub(super) fn prove_direct_safe_store_region(
        &self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<Option<GbaMachineDirectSafeStoreProof>, DolrusError> {
        let Some(surface) = self.memory_map.direct_safe_store_surface(address, access_width) else {
            return Ok(None);
        };
        let region_kind = direct_safe_store_surface_region_kind(surface);
        let facts = self.direct_safe_store_region_facts(region_kind, address, access_width)?;
        Ok(Some(GbaMachineDirectSafeStoreProof::new(address, access_width, facts, surface)))
    }

    fn direct_safe_region_facts_are_current(
        &self,
        region_kind: GbaMachineExecutionRegionKind,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        facts: GbaMachineDirectSafeRegionFacts,
    ) -> Result<bool, DolrusError> {
        let aligned_address = access_width.aligned_address(address);
        Ok(facts.is_current(
            region_kind
                .is_work_ram()
                .then(|| {
                    self.arm7tdmi_block_store
                        .work_ram_code_generation_stamp(aligned_address)
                })
                .flatten(),
            self.memory_map
                .io_register_bank()?
                .waitstate_timing_generation(),
        ))
    }

    fn direct_safe_load_region_facts(
        &self,
        region_kind: GbaMachineExecutionRegionKind,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<GbaMachineDirectSafeRegionFacts, DolrusError> {
        let aligned_address = access_width.aligned_address(address);
        Ok(GbaMachineDirectSafeRegionFacts::load(
            region_kind,
            region_kind
                .is_work_ram()
                .then(|| {
                    self.arm7tdmi_block_store
                        .work_ram_code_generation_stamp(aligned_address)
                })
                .flatten(),
            self.memory_map
                .io_register_bank()?
                .waitstate_timing_generation(),
        ))
    }

    fn direct_safe_store_region_facts(
        &self,
        region_kind: GbaMachineExecutionRegionKind,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<GbaMachineDirectSafeRegionFacts, DolrusError> {
        let aligned_address = access_width.aligned_address(address);
        Ok(GbaMachineDirectSafeRegionFacts::store(
            region_kind,
            region_kind
                .is_work_ram()
                .then(|| {
                    self.arm7tdmi_block_store
                        .work_ram_code_generation_stamp(aligned_address)
                })
                .flatten(),
            self.memory_map
                .io_register_bank()?
                .waitstate_timing_generation(),
        ))
    }
}

const fn direct_safe_load_surface_region_kind(surface: GbaMemoryMapDirectSafeLoadSurface) -> GbaMachineExecutionRegionKind {
    match surface {
        GbaMemoryMapDirectSafeLoadSurface::Ewram { .. } => GbaMachineExecutionRegionKind::Ewram,
        GbaMemoryMapDirectSafeLoadSurface::GamePakEepromStatusHalfword => GbaMachineExecutionRegionKind::GamePakEeprom,
        GbaMemoryMapDirectSafeLoadSurface::GamePakSave { .. } => GbaMachineExecutionRegionKind::GamePakSave,
        GbaMemoryMapDirectSafeLoadSurface::IoByte { .. }
        | GbaMemoryMapDirectSafeLoadSurface::IoDispstatHalfword
        | GbaMemoryMapDirectSafeLoadSurface::IoDmaHalfword { .. }
        | GbaMemoryMapDirectSafeLoadSurface::IoDmaWord { .. }
        | GbaMemoryMapDirectSafeLoadSurface::IoIeHalfword
        | GbaMemoryMapDirectSafeLoadSurface::IoIfHalfword
        | GbaMemoryMapDirectSafeLoadSurface::IoImeHalfword
        | GbaMemoryMapDirectSafeLoadSurface::IoKeyinputHalfword
        | GbaMemoryMapDirectSafeLoadSurface::IoSoundPsgMixControlByte { .. }
        | GbaMemoryMapDirectSafeLoadSurface::IoSoundPsgMixControlHalfword
        | GbaMemoryMapDirectSafeLoadSurface::IoTimerControlHalfword { .. }
        | GbaMemoryMapDirectSafeLoadSurface::IoVcountHalfword
        | GbaMemoryMapDirectSafeLoadSurface::IoWaitcntHalfword => GbaMachineExecutionRegionKind::Io,
        GbaMemoryMapDirectSafeLoadSurface::Iwram { .. } => GbaMachineExecutionRegionKind::Iwram,
        GbaMemoryMapDirectSafeLoadSurface::Oam { .. } => GbaMachineExecutionRegionKind::Oam,
        GbaMemoryMapDirectSafeLoadSurface::Palette { .. } => GbaMachineExecutionRegionKind::Palette,
        GbaMemoryMapDirectSafeLoadSurface::Rom { .. } => GbaMachineExecutionRegionKind::Rom,
        GbaMemoryMapDirectSafeLoadSurface::Vram { .. } => GbaMachineExecutionRegionKind::Vram,
    }
}

const fn direct_safe_store_surface_region_kind(surface: GbaMemoryMapDirectSafeStoreSurface) -> GbaMachineExecutionRegionKind {
    match surface {
        GbaMemoryMapDirectSafeStoreSurface::Ewram { .. } => GbaMachineExecutionRegionKind::Ewram,
        GbaMemoryMapDirectSafeStoreSurface::Iwram { .. } => GbaMachineExecutionRegionKind::Iwram,
        GbaMemoryMapDirectSafeStoreSurface::Oam { .. } => GbaMachineExecutionRegionKind::Oam,
        GbaMemoryMapDirectSafeStoreSurface::Palette { .. } => GbaMachineExecutionRegionKind::Palette,
        GbaMemoryMapDirectSafeStoreSurface::Vram { .. } => GbaMachineExecutionRegionKind::Vram,
    }
}
