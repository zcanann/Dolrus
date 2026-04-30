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

    pub(super) fn is_sequential_continuation_of(
        self,
        current_access: Self,
    ) -> bool {
        self.access_region == current_access.access_region
            && self.access_width == current_access.access_width
            && self.next_sequential_address == current_access.aligned_address()
    }

    pub(super) const fn access_region(self) -> GbaMachineArm7tdmiAccessRegion {
        self.access_region
    }

    fn aligned_address(self) -> u32 {
        self.next_sequential_address
            .wrapping_sub(self.access_width.byte_count())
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

    #[test]
    fn detects_sequential_continuation_from_preclassified_accesses() {
        let previous_access = GbaMachineArm7tdmiRecordedAccess::new(0x0200_0000, Arm7tdmiMemoryAccessWidth::Word);
        let current_access = GbaMachineArm7tdmiRecordedAccess::new(0x0200_0004, Arm7tdmiMemoryAccessWidth::Word);

        assert!(previous_access.is_sequential_continuation_of(current_access));
    }

    #[test]
    fn rejects_region_or_width_mismatched_continuations() {
        let previous_access = GbaMachineArm7tdmiRecordedAccess::new(0x0200_0000, Arm7tdmiMemoryAccessWidth::Word);
        let different_width_access = GbaMachineArm7tdmiRecordedAccess::new(0x0200_0004, Arm7tdmiMemoryAccessWidth::Halfword);
        let different_region_access = GbaMachineArm7tdmiRecordedAccess::new(0x0300_0004, Arm7tdmiMemoryAccessWidth::Word);

        assert!(!previous_access.is_sequential_continuation_of(different_width_access));
        assert!(!previous_access.is_sequential_continuation_of(different_region_access));
    }
}
