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
    ) -> Self {
        let aligned_address = access_width.aligned_address(address);
        let next_sequential_address = aligned_address.wrapping_add(access_width.byte_count());

        Self {
            access_region: GbaMachineArm7tdmiAccessRegion::from_address(aligned_address),
            access_width,
            next_sequential_address,
        }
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

#[cfg(test)]
mod tests {
    use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;

    use super::GbaMachineArm7tdmiRecordedAccess;

    #[test]
    fn wraps_next_sequential_address_at_the_top_of_the_bus() {
        let recorded_access = GbaMachineArm7tdmiRecordedAccess::new(0xFFFF_FFFC, Arm7tdmiMemoryAccessWidth::Word);

        assert_eq!(recorded_access.next_sequential_address, 0);
    }
}
