#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary {
    pub(super) member_count: u8,
    pub(super) source_instruction_count: u32,
    pub(super) bulk_memory_member_count: u8,
    pub(super) bulk_memory_fill_member_count: u8,
    pub(super) bulk_memory_copy_member_count: u8,
    pub(super) bulk_memory_transfer_byte_count: u64,
    pub(super) bulk_memory_instruction_address_sum: u64,
    pub(super) noop_payload_member_count: u8,
    pub(super) unsupported_payload_member_count: u8,
}

impl GbaMachineArm7tdmiPreparedEffectGroupSerialDispatchSummary {
    pub(crate) const fn member_count(self) -> u8 {
        self.member_count
    }

    pub(crate) const fn source_instruction_count(self) -> u32 {
        self.source_instruction_count
    }

    #[cfg(test)]
    pub(crate) const fn bulk_memory_member_count(self) -> u8 {
        self.bulk_memory_member_count
    }

    #[cfg(test)]
    pub(crate) const fn bulk_memory_fill_member_count(self) -> u8 {
        self.bulk_memory_fill_member_count
    }

    #[cfg(test)]
    pub(crate) const fn bulk_memory_copy_member_count(self) -> u8 {
        self.bulk_memory_copy_member_count
    }

    #[cfg(test)]
    pub(crate) const fn bulk_memory_transfer_byte_count(self) -> u64 {
        self.bulk_memory_transfer_byte_count
    }

    #[cfg(test)]
    pub(crate) const fn bulk_memory_instruction_address_sum(self) -> u64 {
        self.bulk_memory_instruction_address_sum
    }

    #[cfg(test)]
    pub(crate) const fn noop_payload_member_count(self) -> u8 {
        self.noop_payload_member_count
    }

    #[cfg(test)]
    pub(crate) const fn unsupported_payload_member_count(self) -> u8 {
        self.unsupported_payload_member_count
    }

    pub(crate) const fn all_members_are_executable_bulk_memory(self) -> bool {
        self.member_count != 0
            && self.bulk_memory_member_count == self.member_count
            && self.noop_payload_member_count == 0
            && self.unsupported_payload_member_count == 0
    }
}
