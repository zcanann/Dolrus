use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_memory::{GbaMemoryMapDirectSafeLoadSurface, GbaMemoryMapDirectSafeStoreSurface};

use super::GbaMachine;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineExecutionRegionKind {
    Ewram,
    Iwram,
    Rom,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineDirectSafeLoadProof {
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    region_kind: GbaMachineExecutionRegionKind,
    surface: GbaMemoryMapDirectSafeLoadSurface,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineDirectSafeStoreProof {
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    region_kind: GbaMachineExecutionRegionKind,
    surface: GbaMemoryMapDirectSafeStoreSurface,
}

impl GbaMachineExecutionRegionKind {
    pub(super) const fn is_work_ram(self) -> bool {
        matches!(self, Self::Ewram | Self::Iwram)
    }
}

impl GbaMachineDirectSafeLoadProof {
    const fn new(
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        surface: GbaMemoryMapDirectSafeLoadSurface,
    ) -> Self {
        Self {
            address,
            access_width,
            region_kind: direct_safe_load_surface_region_kind(surface),
            surface,
        }
    }

    pub(super) const fn address(self) -> u32 {
        self.address
    }

    pub(super) const fn access_width(self) -> Arm7tdmiMemoryAccessWidth {
        self.access_width
    }

    pub(super) const fn region_kind(self) -> GbaMachineExecutionRegionKind {
        self.region_kind
    }

    pub(super) const fn load_surface(self) -> GbaMemoryMapDirectSafeLoadSurface {
        self.surface
    }
}

impl GbaMachineDirectSafeStoreProof {
    const fn new(
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        surface: GbaMemoryMapDirectSafeStoreSurface,
    ) -> Self {
        Self {
            address,
            access_width,
            region_kind: direct_safe_store_surface_region_kind(surface),
            surface,
        }
    }

    pub(super) const fn address(self) -> u32 {
        self.address
    }

    pub(super) const fn access_width(self) -> Arm7tdmiMemoryAccessWidth {
        self.access_width
    }

    pub(super) const fn store_surface(self) -> GbaMemoryMapDirectSafeStoreSurface {
        self.surface
    }

    pub(super) const fn invalidates_code_on_write(self) -> bool {
        self.region_kind.is_work_ram()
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

        Ok(Some(GbaMachineDirectSafeLoadProof::new(address, access_width, surface)))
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

    pub(super) fn prove_direct_safe_store_region(
        &self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Option<GbaMachineDirectSafeStoreProof> {
        let surface = self
            .memory_map
            .direct_safe_store_surface(address, access_width)?;
        Some(GbaMachineDirectSafeStoreProof::new(address, access_width, surface))
    }
}

const fn direct_safe_load_surface_region_kind(surface: GbaMemoryMapDirectSafeLoadSurface) -> GbaMachineExecutionRegionKind {
    match surface {
        GbaMemoryMapDirectSafeLoadSurface::Ewram { .. } => GbaMachineExecutionRegionKind::Ewram,
        GbaMemoryMapDirectSafeLoadSurface::Iwram { .. } => GbaMachineExecutionRegionKind::Iwram,
        GbaMemoryMapDirectSafeLoadSurface::Rom { .. } => GbaMachineExecutionRegionKind::Rom,
    }
}

const fn direct_safe_store_surface_region_kind(surface: GbaMemoryMapDirectSafeStoreSurface) -> GbaMachineExecutionRegionKind {
    match surface {
        GbaMemoryMapDirectSafeStoreSurface::Ewram { .. } => GbaMachineExecutionRegionKind::Ewram,
        GbaMemoryMapDirectSafeStoreSurface::Iwram { .. } => GbaMachineExecutionRegionKind::Iwram,
    }
}
