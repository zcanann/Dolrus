use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;

use super::access_cycles::GbaMachineArm7tdmiAccessRegion;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiRecordedAccess {
    access_region: GbaMachineArm7tdmiAccessRegion,
    access_width: Arm7tdmiMemoryAccessWidth,
    next_sequential_address: u32,
}

impl GbaMachineArm7tdmiRecordedAccess {
    pub(super) fn new(
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<Self, DolrusError> {
        let aligned_address = access_width.aligned_address(address);
        let next_sequential_address = aligned_address
            .checked_add(access_width.byte_count())
            .ok_or_else(|| DolrusError::new(format!("GBA ARM7TDMI timing address 0x{aligned_address:08X} overflowed")))?;

        Ok(Self {
            access_region: GbaMachineArm7tdmiAccessRegion::from_address(aligned_address),
            access_width,
            next_sequential_address,
        })
    }

    pub(super) fn is_sequential_continuation(
        self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> bool {
        let aligned_address = access_width.aligned_address(address);

        self.access_region == GbaMachineArm7tdmiAccessRegion::from_address(aligned_address)
            && self.access_width == access_width
            && self.next_sequential_address == aligned_address
    }

    pub(super) const fn access_region(self) -> GbaMachineArm7tdmiAccessRegion {
        self.access_region
    }
}
