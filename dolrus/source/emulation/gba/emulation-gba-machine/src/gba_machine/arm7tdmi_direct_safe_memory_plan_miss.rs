use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;

use super::arm7tdmi_block_store::GbaMachineArm7tdmiBlockMemoryPlanKind;
use crate::gba_machine_arm7tdmi_performance_counters::{
    GbaMachineArm7tdmiDirectSafeMemoryPlanMissEffectKind, GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic {
    pub(super) reason: GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason,
    pub(super) address: Option<u32>,
    pub(super) access_width: Option<Arm7tdmiMemoryAccessWidth>,
}

impl GbaMachineArm7tdmiDirectSafeMemoryPlanMissDiagnostic {
    pub(super) const fn new(
        reason: GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason,
        address: Option<u32>,
        access_width: Option<Arm7tdmiMemoryAccessWidth>,
    ) -> Self {
        Self { reason, address, access_width }
    }
}

pub(super) const fn direct_safe_memory_plan_missing_effect_kind(
    memory_plan_kind: GbaMachineArm7tdmiBlockMemoryPlanKind
) -> Option<GbaMachineArm7tdmiDirectSafeMemoryPlanMissEffectKind> {
    match memory_plan_kind {
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadImmediate
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleLoadRegisterOffset
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadImmediate
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordSignedLoadRegisterOffset
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLiteralLoad
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadImmediateOffset
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbLoadRegisterOffset => Some(GbaMachineArm7tdmiDirectSafeMemoryPlanMissEffectKind::Load),
        GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreImmediate
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmSingleStoreRegisterOffset
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreImmediate
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmHalfwordStoreRegisterOffset
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreImmediateOffset
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbStoreRegisterOffset => Some(GbaMachineArm7tdmiDirectSafeMemoryPlanMissEffectKind::Store),
        GbaMachineArm7tdmiBlockMemoryPlanKind::None
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ArmBlockDataTransfer
        | GbaMachineArm7tdmiBlockMemoryPlanKind::ThumbBlockDataTransfer => None,
    }
}

pub(super) const fn classify_direct_safe_load_plan_surface_miss_reason(
    address: u32,
    _access_width: Arm7tdmiMemoryAccessWidth,
) -> GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason {
    match address >> 24 {
        0x02 | 0x03 => GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::SurfaceUnavailable,
        0x08..=0x0C => GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::SurfaceUnavailable,
        _ => GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedRegion,
    }
}

pub(super) const fn classify_direct_safe_store_plan_surface_miss_reason(address: u32) -> GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason {
    match address >> 24 {
        0x02 | 0x03 => GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::SurfaceUnavailable,
        _ => GbaMachineArm7tdmiDirectSafeMemoryPlanMissReason::UnsupportedRegion,
    }
}
