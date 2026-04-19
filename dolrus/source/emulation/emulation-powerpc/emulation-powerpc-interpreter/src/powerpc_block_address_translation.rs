use common_errors::DolrusError;
use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

const POWERPC_CURRENT_MEM1_CACHED_BASE_ADDRESS: u32 = 0x8000_0000;
const POWERPC_CURRENT_MEM1_CACHED_END_ADDRESS: u32 = 0x8180_0000;
const POWERPC_SEGMENT_REGISTER_DIRECT_STORE_BIT: u32 = 0x8000_0000;
const POWERPC_SEGMENT_REGISTER_SUPERVISOR_KEY_BIT: u32 = 0x4000_0000;
const POWERPC_SEGMENT_REGISTER_USER_KEY_BIT: u32 = 0x2000_0000;
const POWERPC_SEGMENT_REGISTER_NO_EXECUTE_BIT: u32 = 0x1000_0000;
const POWERPC_SEGMENT_REGISTER_VIRTUAL_SEGMENT_ID_MASK: u32 = 0x00FF_FFFF;
const POWERPC_PAGE_INDEX_MASK: u32 = 0xFFFF;
const POWERPC_ABBREVIATED_PAGE_INDEX_MASK: u32 = 0x3F;
const POWERPC_PRIMARY_HASH_MASK: u32 = 0x7FFFF;
const POWERPC_PAGE_TABLE_ENTRY_BYTE_COUNT: u32 = 8;
const POWERPC_PAGE_TABLE_ENTRY_WORD_0_VALID_BIT: u32 = 0x8000_0000;
const POWERPC_PAGE_TABLE_ENTRY_WORD_0_HASH_IDENTIFIER_BIT: u32 = 0x40;
const POWERPC_PAGE_TABLE_ENTRY_WORD_0_ABBREVIATED_PAGE_INDEX_MASK: u32 = 0x3F;
const POWERPC_PAGE_TABLE_ENTRY_WORD_1_REFERENCED_BIT: u32 = 0x0000_0100;
const POWERPC_PAGE_TABLE_ENTRY_WORD_1_CHANGED_BIT: u32 = 0x0000_0080;
const POWERPC_PAGE_TABLE_ENTRY_WORD_1_PHYSICAL_PAGE_NUMBER_MASK: u32 = 0xFFFF_F000;
const POWERPC_PAGE_TABLE_ENTRY_WORD_1_PAGE_PROTECTION_MASK: u32 = 0x3;
const POWERPC_SDR1_HASH_TABLE_ORIGIN_MASK: u32 = 0xFFFF_0000;
const POWERPC_SDR1_HASH_TABLE_MASK_MASK: u32 = 0x1FF;

pub trait PowerPcBlockAddressTranslationExecutionState {
    fn block_address_translation_context(&self) -> &'static str;

    fn machine_state_register_value(&self) -> MachineStateRegister;

    fn sdr1_value(&self) -> u32;

    fn segment_register_value(
        &self,
        segment_register_index: usize,
    ) -> Result<u32, DolrusError>;

    fn bat_register_value(
        &self,
        bat_register_index: usize,
    ) -> Result<u32, DolrusError>;
}

pub trait PowerPcBlockAddressTranslationPageTableAccess {
    fn read_page_table_word(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError>;

    fn write_page_table_word(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PowerPcAddressTranslationFault {
    InstructionPageFault { effective_address: u32 },
    InstructionProtectionFault { effective_address: u32 },
    DataPageFault { effective_address: u32, is_write: bool },
    DataProtectionFault { effective_address: u32, is_write: bool },
}

#[derive(Debug)]
pub enum PowerPcAddressTranslationError {
    Fault(PowerPcAddressTranslationFault),
    Fatal(DolrusError),
}

impl PowerPcAddressTranslationError {
    fn into_dolrus_error(self) -> DolrusError {
        match self {
            Self::Fault(translation_fault) => DolrusError::new(match translation_fault {
                PowerPcAddressTranslationFault::InstructionPageFault { effective_address } => {
                    format!("instruction storage page fault at effective address 0x{effective_address:08X}")
                }
                PowerPcAddressTranslationFault::InstructionProtectionFault { effective_address } => {
                    format!("instruction storage protection fault at effective address 0x{effective_address:08X}")
                }
                PowerPcAddressTranslationFault::DataPageFault { effective_address, is_write } => format!(
                    "data storage page fault during {} at effective address 0x{effective_address:08X}",
                    if is_write { "write" } else { "read" }
                ),
                PowerPcAddressTranslationFault::DataProtectionFault { effective_address, is_write } => format!(
                    "data storage protection fault during {} at effective address 0x{effective_address:08X}",
                    if is_write { "write" } else { "read" }
                ),
            }),
            Self::Fatal(error) => error,
        }
    }
}

pub fn translate_instruction_effective_address<ExecutionState>(
    execution_state: &ExecutionState,
    effective_address: u32,
    page_table_access: &mut impl PowerPcBlockAddressTranslationPageTableAccess,
) -> Result<u32, DolrusError>
where
    ExecutionState: PowerPcBlockAddressTranslationExecutionState,
{
    try_translate_instruction_effective_address(execution_state, effective_address, page_table_access)
        .map_err(PowerPcAddressTranslationError::into_dolrus_error)
}

pub fn translate_data_read_effective_address<ExecutionState>(
    execution_state: &ExecutionState,
    effective_address: u32,
    page_table_access: &mut impl PowerPcBlockAddressTranslationPageTableAccess,
) -> Result<u32, DolrusError>
where
    ExecutionState: PowerPcBlockAddressTranslationExecutionState,
{
    try_translate_data_read_effective_address(execution_state, effective_address, page_table_access).map_err(PowerPcAddressTranslationError::into_dolrus_error)
}

pub fn translate_data_write_effective_address<ExecutionState>(
    execution_state: &ExecutionState,
    effective_address: u32,
    page_table_access: &mut impl PowerPcBlockAddressTranslationPageTableAccess,
) -> Result<u32, DolrusError>
where
    ExecutionState: PowerPcBlockAddressTranslationExecutionState,
{
    try_translate_data_write_effective_address(execution_state, effective_address, page_table_access).map_err(PowerPcAddressTranslationError::into_dolrus_error)
}

pub fn try_translate_instruction_effective_address<ExecutionState>(
    execution_state: &ExecutionState,
    effective_address: u32,
    page_table_access: &mut impl PowerPcBlockAddressTranslationPageTableAccess,
) -> Result<u32, PowerPcAddressTranslationError>
where
    ExecutionState: PowerPcBlockAddressTranslationExecutionState,
{
    translate_effective_address(
        execution_state,
        effective_address,
        PowerPcBlockAddressTranslationAccessKind::InstructionFetch,
        page_table_access,
    )
}

pub fn try_translate_data_read_effective_address<ExecutionState>(
    execution_state: &ExecutionState,
    effective_address: u32,
    page_table_access: &mut impl PowerPcBlockAddressTranslationPageTableAccess,
) -> Result<u32, PowerPcAddressTranslationError>
where
    ExecutionState: PowerPcBlockAddressTranslationExecutionState,
{
    translate_effective_address(
        execution_state,
        effective_address,
        PowerPcBlockAddressTranslationAccessKind::DataRead,
        page_table_access,
    )
}

pub fn try_translate_data_write_effective_address<ExecutionState>(
    execution_state: &ExecutionState,
    effective_address: u32,
    page_table_access: &mut impl PowerPcBlockAddressTranslationPageTableAccess,
) -> Result<u32, PowerPcAddressTranslationError>
where
    ExecutionState: PowerPcBlockAddressTranslationExecutionState,
{
    translate_effective_address(
        execution_state,
        effective_address,
        PowerPcBlockAddressTranslationAccessKind::DataWrite,
        page_table_access,
    )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PowerPcBlockAddressTranslationAccessKind {
    InstructionFetch,
    DataRead,
    DataWrite,
}

impl PowerPcBlockAddressTranslationAccessKind {
    const fn bat_array_base_index(self) -> usize {
        match self {
            Self::InstructionFetch => 0,
            Self::DataRead | Self::DataWrite => 8,
        }
    }

    const fn relocated(
        self,
        machine_state_register: MachineStateRegister,
    ) -> bool {
        match self {
            Self::InstructionFetch => machine_state_register.instruction_relocation_enabled,
            Self::DataRead | Self::DataWrite => machine_state_register.data_relocation_enabled,
        }
    }

    const fn allows_protection_check(
        self,
        protection_bits: u32,
    ) -> bool {
        match self {
            Self::InstructionFetch | Self::DataRead => protection_bits != 0,
            Self::DataWrite => protection_bits == 0b10,
        }
    }

    const fn page_fault(
        self,
        effective_address: u32,
    ) -> PowerPcAddressTranslationFault {
        match self {
            Self::InstructionFetch => PowerPcAddressTranslationFault::InstructionPageFault { effective_address },
            Self::DataRead => PowerPcAddressTranslationFault::DataPageFault {
                effective_address,
                is_write: false,
            },
            Self::DataWrite => PowerPcAddressTranslationFault::DataPageFault {
                effective_address,
                is_write: true,
            },
        }
    }

    const fn protection_fault(
        self,
        effective_address: u32,
    ) -> PowerPcAddressTranslationFault {
        match self {
            Self::InstructionFetch => PowerPcAddressTranslationFault::InstructionProtectionFault { effective_address },
            Self::DataRead => PowerPcAddressTranslationFault::DataProtectionFault {
                effective_address,
                is_write: false,
            },
            Self::DataWrite => PowerPcAddressTranslationFault::DataProtectionFault {
                effective_address,
                is_write: true,
            },
        }
    }

    const fn accessed_page_table_entry_word_1_bits(self) -> u32 {
        match self {
            Self::InstructionFetch | Self::DataRead => POWERPC_PAGE_TABLE_ENTRY_WORD_1_REFERENCED_BIT,
            Self::DataWrite => POWERPC_PAGE_TABLE_ENTRY_WORD_1_REFERENCED_BIT | POWERPC_PAGE_TABLE_ENTRY_WORD_1_CHANGED_BIT,
        }
    }
}

fn translate_effective_address<ExecutionState>(
    execution_state: &ExecutionState,
    effective_address: u32,
    access_kind: PowerPcBlockAddressTranslationAccessKind,
    page_table_access: &mut impl PowerPcBlockAddressTranslationPageTableAccess,
) -> Result<u32, PowerPcAddressTranslationError>
where
    ExecutionState: PowerPcBlockAddressTranslationExecutionState,
{
    let machine_state_register = execution_state.machine_state_register_value();
    if !access_kind.relocated(machine_state_register) {
        return Ok(effective_address);
    }

    for bat_pair_index in 0..4 {
        let upper_register_index = access_kind.bat_array_base_index() + (bat_pair_index * 2);
        let lower_register_index = upper_register_index + 1;
        let upper_register_value = execution_state
            .bat_register_value(upper_register_index)
            .map_err(PowerPcAddressTranslationError::Fatal)?;
        let lower_register_value = execution_state
            .bat_register_value(lower_register_index)
            .map_err(PowerPcAddressTranslationError::Fatal)?;

        if !bat_entry_is_valid_for_privilege(upper_register_value, machine_state_register.privilege_level) {
            continue;
        }

        let block_mask =
            decode_bat_block_compare_mask(execution_state, upper_register_index, upper_register_value).map_err(PowerPcAddressTranslationError::Fatal)?;
        let effective_block_index = effective_address >> 17;
        let effective_base_block_index = decode_bat_upper_block_index(upper_register_value) & block_mask;
        if (effective_block_index & block_mask) != effective_base_block_index {
            continue;
        }

        let protection_bits = lower_register_value & 0b11;
        if !access_kind.allows_protection_check(protection_bits) {
            return Err(PowerPcAddressTranslationError::Fault(access_kind.protection_fault(effective_address)));
        }

        let block_offset_mask = decode_bat_block_offset_mask(upper_register_value).map_err(PowerPcAddressTranslationError::Fatal)?;
        let physical_base_address = (decode_bat_lower_block_index(lower_register_value) & block_mask) << 17;
        return Ok(physical_base_address | (effective_address & block_offset_mask));
    }

    if (POWERPC_CURRENT_MEM1_CACHED_BASE_ADDRESS..POWERPC_CURRENT_MEM1_CACHED_END_ADDRESS).contains(&effective_address) {
        return Ok(effective_address);
    }

    match try_translate_hashed_page_table_address(execution_state, effective_address, access_kind, page_table_access)? {
        Some(translated_address) => Ok(translated_address),
        None => Err(PowerPcAddressTranslationError::Fault(access_kind.page_fault(effective_address))),
    }
}

fn try_translate_hashed_page_table_address<ExecutionState>(
    execution_state: &ExecutionState,
    effective_address: u32,
    access_kind: PowerPcBlockAddressTranslationAccessKind,
    page_table_access: &mut impl PowerPcBlockAddressTranslationPageTableAccess,
) -> Result<Option<u32>, PowerPcAddressTranslationError>
where
    ExecutionState: PowerPcBlockAddressTranslationExecutionState,
{
    let segment_register_index = ((effective_address >> 28) & 0xF) as usize;
    let segment_register_value = execution_state
        .segment_register_value(segment_register_index)
        .map_err(PowerPcAddressTranslationError::Fatal)?;
    let segment_descriptor =
        decode_segment_descriptor(execution_state, segment_register_index, segment_register_value).map_err(PowerPcAddressTranslationError::Fatal)?;
    let page_index = (effective_address >> 12) & POWERPC_PAGE_INDEX_MASK;
    let abbreviated_page_index = (page_index >> 10) & POWERPC_ABBREVIATED_PAGE_INDEX_MASK;
    let primary_hash = ((segment_descriptor.virtual_segment_id & POWERPC_PRIMARY_HASH_MASK) ^ page_index) & POWERPC_PRIMARY_HASH_MASK;
    let secondary_hash = (!primary_hash) & POWERPC_PRIMARY_HASH_MASK;

    for (hash_value, uses_secondary_hash) in [(primary_hash, false), (secondary_hash, true)] {
        let page_table_entry_group_address =
            decode_page_table_entry_group_address(execution_state, hash_value).map_err(PowerPcAddressTranslationError::Fatal)?;
        for page_table_entry_index in 0..8u32 {
            let page_table_entry_address = page_table_entry_group_address + (page_table_entry_index * POWERPC_PAGE_TABLE_ENTRY_BYTE_COUNT);
            let page_table_entry_word_0 = page_table_access
                .read_page_table_word(page_table_entry_address)
                .map_err(PowerPcAddressTranslationError::Fatal)?;
            if !page_table_entry_matches(
                page_table_entry_word_0,
                segment_descriptor.virtual_segment_id,
                abbreviated_page_index,
                uses_secondary_hash,
            ) {
                continue;
            }

            let page_table_entry_word_1 = page_table_access
                .read_page_table_word(page_table_entry_address + 4)
                .map_err(PowerPcAddressTranslationError::Fatal)?;
            if access_kind == PowerPcBlockAddressTranslationAccessKind::InstructionFetch && segment_descriptor.no_execute {
                return Err(PowerPcAddressTranslationError::Fault(access_kind.protection_fault(effective_address)));
            }

            let page_protection_bits = page_table_entry_word_1 & POWERPC_PAGE_TABLE_ENTRY_WORD_1_PAGE_PROTECTION_MASK;
            if !page_translation_access_is_allowed(
                access_kind,
                segment_descriptor,
                execution_state.machine_state_register_value(),
                page_protection_bits,
            ) {
                return Err(PowerPcAddressTranslationError::Fault(access_kind.protection_fault(effective_address)));
            }

            let updated_page_table_entry_word_1 = page_table_entry_word_1 | access_kind.accessed_page_table_entry_word_1_bits();
            if updated_page_table_entry_word_1 != page_table_entry_word_1 {
                page_table_access
                    .write_page_table_word(page_table_entry_address + 4, updated_page_table_entry_word_1)
                    .map_err(PowerPcAddressTranslationError::Fatal)?;
            }

            return Ok(Some(
                (updated_page_table_entry_word_1 & POWERPC_PAGE_TABLE_ENTRY_WORD_1_PHYSICAL_PAGE_NUMBER_MASK) | (effective_address & 0xFFF),
            ));
        }
    }

    Ok(None)
}

fn decode_bat_block_compare_mask<ExecutionState>(
    execution_state: &ExecutionState,
    bat_upper_register_index: usize,
    upper_register_value: u32,
) -> Result<u32, DolrusError>
where
    ExecutionState: PowerPcBlockAddressTranslationExecutionState,
{
    let block_length_mask = decode_bat_block_length_mask(upper_register_value)?;
    let _ = execution_state;
    let _ = bat_upper_register_index;
    Ok((!block_length_mask) & 0x7FFF)
}

fn decode_page_table_entry_group_address<ExecutionState>(
    execution_state: &ExecutionState,
    hash_value: u32,
) -> Result<u32, DolrusError>
where
    ExecutionState: PowerPcBlockAddressTranslationExecutionState,
{
    let sdr1 = execution_state.sdr1_value();
    let hash_table_mask = sdr1 & POWERPC_SDR1_HASH_TABLE_MASK_MASK;
    if hash_table_mask != 0 && (hash_table_mask & (hash_table_mask + 1)) != 0 {
        return Err(DolrusError::new(format!(
            "{} has unsupported SDR1 HTABMASK 0b{hash_table_mask:09b} in SDR1 value 0x{sdr1:08X}",
            execution_state.block_address_translation_context()
        )));
    }

    let page_table_entry_group_index_mask = (hash_table_mask << 10) | 0x3FF;
    Ok((sdr1 & POWERPC_SDR1_HASH_TABLE_ORIGIN_MASK) | ((hash_value & page_table_entry_group_index_mask) << 6))
}

fn decode_segment_descriptor<ExecutionState>(
    execution_state: &ExecutionState,
    segment_register_index: usize,
    segment_register_value: u32,
) -> Result<PowerPcSegmentDescriptor, DolrusError>
where
    ExecutionState: PowerPcBlockAddressTranslationExecutionState,
{
    if (segment_register_value & POWERPC_SEGMENT_REGISTER_DIRECT_STORE_BIT) != 0 {
        return Err(DolrusError::new(format!(
            "{} does not yet support page translation through direct-store segment register {} value 0x{segment_register_value:08X}",
            execution_state.block_address_translation_context(),
            segment_register_index,
        )));
    }

    Ok(PowerPcSegmentDescriptor {
        supervisor_key: (segment_register_value & POWERPC_SEGMENT_REGISTER_SUPERVISOR_KEY_BIT) != 0,
        user_key: (segment_register_value & POWERPC_SEGMENT_REGISTER_USER_KEY_BIT) != 0,
        no_execute: (segment_register_value & POWERPC_SEGMENT_REGISTER_NO_EXECUTE_BIT) != 0,
        virtual_segment_id: segment_register_value & POWERPC_SEGMENT_REGISTER_VIRTUAL_SEGMENT_ID_MASK,
    })
}

fn page_table_entry_matches(
    page_table_entry_word_0: u32,
    virtual_segment_id: u32,
    abbreviated_page_index: u32,
    uses_secondary_hash: bool,
) -> bool {
    (page_table_entry_word_0 & POWERPC_PAGE_TABLE_ENTRY_WORD_0_VALID_BIT) != 0
        && ((page_table_entry_word_0 >> 7) & POWERPC_SEGMENT_REGISTER_VIRTUAL_SEGMENT_ID_MASK) == virtual_segment_id
        && (page_table_entry_word_0 & POWERPC_PAGE_TABLE_ENTRY_WORD_0_ABBREVIATED_PAGE_INDEX_MASK) == abbreviated_page_index
        && ((page_table_entry_word_0 & POWERPC_PAGE_TABLE_ENTRY_WORD_0_HASH_IDENTIFIER_BIT) != 0) == uses_secondary_hash
}

fn page_translation_access_is_allowed(
    access_kind: PowerPcBlockAddressTranslationAccessKind,
    segment_descriptor: PowerPcSegmentDescriptor,
    machine_state_register: MachineStateRegister,
    page_protection_bits: u32,
) -> bool {
    let selected_key = match machine_state_register.privilege_level {
        PowerPcPrivilegeLevel::Supervisor => segment_descriptor.supervisor_key,
        PowerPcPrivilegeLevel::User => segment_descriptor.user_key,
    };

    match access_kind {
        PowerPcBlockAddressTranslationAccessKind::InstructionFetch | PowerPcBlockAddressTranslationAccessKind::DataRead => {
            if selected_key {
                page_protection_bits != 0b00
            } else {
                true
            }
        }
        PowerPcBlockAddressTranslationAccessKind::DataWrite => {
            if selected_key {
                page_protection_bits == 0b10
            } else {
                page_protection_bits != 0b11
            }
        }
    }
}

fn decode_bat_block_offset_mask(upper_register_value: u32) -> Result<u32, DolrusError> {
    let block_length_mask = decode_bat_block_length_mask(upper_register_value)?;
    let variable_block_bits = block_length_mask.count_ones();
    Ok((1u32 << (17 + variable_block_bits)) - 1)
}

fn decode_bat_block_length_mask(upper_register_value: u32) -> Result<u32, DolrusError> {
    let block_length_mask = (upper_register_value >> 2) & 0x07FF;
    if block_length_mask != 0 && (block_length_mask & (block_length_mask + 1)) != 0 {
        return Err(DolrusError::new(format!(
            "unsupported BAT block-length encoding 0b{block_length_mask:011b} in upper register value 0x{upper_register_value:08X}"
        )));
    }

    Ok(block_length_mask)
}

const fn decode_bat_upper_block_index(upper_register_value: u32) -> u32 {
    upper_register_value >> 17
}

const fn decode_bat_lower_block_index(lower_register_value: u32) -> u32 {
    lower_register_value >> 17
}

const fn bat_entry_is_valid_for_privilege(
    upper_register_value: u32,
    privilege_level: PowerPcPrivilegeLevel,
) -> bool {
    match privilege_level {
        PowerPcPrivilegeLevel::Supervisor => (upper_register_value & 0b10) != 0,
        PowerPcPrivilegeLevel::User => (upper_register_value & 0b1) != 0,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PowerPcSegmentDescriptor {
    supervisor_key: bool,
    user_key: bool,
    no_execute: bool,
    virtual_segment_id: u32,
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;
    use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

    use super::{
        POWERPC_ABBREVIATED_PAGE_INDEX_MASK, POWERPC_PAGE_INDEX_MASK, POWERPC_PAGE_TABLE_ENTRY_WORD_0_VALID_BIT, POWERPC_PAGE_TABLE_ENTRY_WORD_1_CHANGED_BIT,
        POWERPC_PAGE_TABLE_ENTRY_WORD_1_PHYSICAL_PAGE_NUMBER_MASK, POWERPC_PAGE_TABLE_ENTRY_WORD_1_REFERENCED_BIT, POWERPC_PRIMARY_HASH_MASK,
        POWERPC_SDR1_HASH_TABLE_MASK_MASK, POWERPC_SDR1_HASH_TABLE_ORIGIN_MASK, POWERPC_SEGMENT_REGISTER_VIRTUAL_SEGMENT_ID_MASK,
        PowerPcAddressTranslationError, PowerPcAddressTranslationFault, PowerPcBlockAddressTranslationExecutionState,
        PowerPcBlockAddressTranslationPageTableAccess, translate_data_read_effective_address, translate_data_write_effective_address,
        translate_instruction_effective_address, try_translate_data_write_effective_address, try_translate_instruction_effective_address,
    };

    #[derive(Clone, Debug, Eq, PartialEq)]
    struct TestExecutionState {
        machine_state_register: MachineStateRegister,
        sdr1: u32,
        segment_registers: [u32; 16],
        bat_registers: [u32; 16],
    }

    impl Default for TestExecutionState {
        fn default() -> Self {
            Self {
                machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false),
                sdr1: 0,
                segment_registers: [0; 16],
                bat_registers: [0; 16],
            }
        }
    }

    impl PowerPcBlockAddressTranslationExecutionState for TestExecutionState {
        fn block_address_translation_context(&self) -> &'static str {
            "test powerpc interpreter"
        }

        fn machine_state_register_value(&self) -> MachineStateRegister {
            self.machine_state_register
        }

        fn sdr1_value(&self) -> u32 {
            self.sdr1
        }

        fn segment_register_value(
            &self,
            segment_register_index: usize,
        ) -> Result<u32, DolrusError> {
            self.segment_registers
                .get(segment_register_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("invalid segment register index {segment_register_index}")))
        }

        fn bat_register_value(
            &self,
            bat_register_index: usize,
        ) -> Result<u32, DolrusError> {
            self.bat_registers
                .get(bat_register_index)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("invalid BAT register index {bat_register_index}")))
        }
    }

    #[derive(Clone, Debug, Default, Eq, PartialEq)]
    struct TestPageTableAccess {
        word_entries: Vec<(u32, u32)>,
    }

    impl TestPageTableAccess {
        fn from_word_entries(word_entries: Vec<(u32, u32)>) -> Self {
            Self { word_entries }
        }
    }

    impl PowerPcBlockAddressTranslationPageTableAccess for TestPageTableAccess {
        fn read_page_table_word(
            &mut self,
            address: u32,
        ) -> Result<u32, DolrusError> {
            read_test_word(&self.word_entries, address)
        }

        fn write_page_table_word(
            &mut self,
            address: u32,
            value: u32,
        ) -> Result<(), DolrusError> {
            write_test_word(&mut self.word_entries, address, value)
        }
    }

    #[test]
    fn leaves_addresses_untranslated_when_relocation_is_disabled() {
        let execution_state = TestExecutionState::default();
        let mut page_table_access = TestPageTableAccess::default();

        assert_eq!(
            translate_instruction_effective_address(&execution_state, 0x9000_3400, &mut page_table_access).unwrap(),
            0x9000_3400
        );
        assert_eq!(
            translate_data_read_effective_address(&execution_state, 0x9000_3200, &mut page_table_access).unwrap(),
            0x9000_3200
        );
        assert_eq!(
            translate_data_write_effective_address(&execution_state, 0x9000_3204, &mut page_table_access).unwrap(),
            0x9000_3204
        );
    }

    #[test]
    fn translates_instruction_and_data_effective_addresses_through_matching_bats() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, true),
            ..TestExecutionState::default()
        };
        execution_state.bat_registers[0] = bat_upper_register(0x9000_0000, 0, true, false);
        execution_state.bat_registers[1] = bat_lower_register(0x0000_0000, 0b10);
        execution_state.bat_registers[8] = bat_upper_register(0x9000_0000, 0, true, false);
        execution_state.bat_registers[9] = bat_lower_register(0x0000_0000, 0b10);
        let mut page_table_access = TestPageTableAccess::default();

        assert_eq!(
            translate_instruction_effective_address(&execution_state, 0x9000_3400, &mut page_table_access).unwrap(),
            0x0000_3400
        );
        assert_eq!(
            translate_data_read_effective_address(&execution_state, 0x9000_3200, &mut page_table_access).unwrap(),
            0x0000_3200
        );
        assert_eq!(
            translate_data_write_effective_address(&execution_state, 0x9000_3204, &mut page_table_access).unwrap(),
            0x0000_3204
        );
    }

    #[test]
    fn matches_user_valid_bats_when_running_in_user_mode() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, false),
            ..TestExecutionState::default()
        };
        execution_state.bat_registers[0] = bat_upper_register(0x9000_0000, 0, false, true);
        execution_state.bat_registers[1] = bat_lower_register(0x0000_0000, 0b01);
        let mut page_table_access = TestPageTableAccess::default();

        assert_eq!(
            translate_instruction_effective_address(&execution_state, 0x9000_1234, &mut page_table_access).unwrap(),
            0x0000_1234
        );
    }

    #[test]
    fn rejects_bat_block_encodings_that_are_not_contiguous_low_bits() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, false),
            ..TestExecutionState::default()
        };
        execution_state.bat_registers[0] = (0x9000_0000 & 0xFFFE_0000) | (0b000_0000_0101 << 2) | 0b10;
        execution_state.bat_registers[1] = bat_lower_register(0x0000_0000, 0b10);
        let mut page_table_access = TestPageTableAccess::default();

        let translation_error = translate_instruction_effective_address(&execution_state, 0x9000_0100, &mut page_table_access).unwrap_err();

        assert_eq!(
            translation_error.message(),
            "unsupported BAT block-length encoding 0b00000000101 in upper register value 0x90000016"
        );
    }

    #[test]
    fn rejects_protected_data_writes_after_a_bat_match() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, true),
            ..TestExecutionState::default()
        };
        execution_state.bat_registers[8] = bat_upper_register(0x9000_0000, 0, true, false);
        execution_state.bat_registers[9] = bat_lower_register(0x0000_0000, 0b01);
        let mut page_table_access = TestPageTableAccess::default();

        let translation_error = try_translate_data_write_effective_address(&execution_state, 0x9000_3200, &mut page_table_access).unwrap_err();

        assert!(matches!(
            translation_error,
            PowerPcAddressTranslationError::Fault(PowerPcAddressTranslationFault::DataProtectionFault {
                effective_address: 0x9000_3200,
                is_write: true,
            })
        ));
    }

    #[test]
    fn reports_missing_page_translation_when_no_bat_matches_a_relocated_address() {
        let execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, false),
            ..TestExecutionState::default()
        };
        let mut page_table_access = TestPageTableAccess::default();

        let translation_error = try_translate_instruction_effective_address(&execution_state, 0x9000_3400, &mut page_table_access).unwrap_err();

        assert!(matches!(
            translation_error,
            PowerPcAddressTranslationError::Fault(PowerPcAddressTranslationFault::InstructionPageFault {
                effective_address: 0x9000_3400,
            })
        ));
    }

    #[test]
    fn preserves_the_existing_cached_mem1_window_when_relocation_is_enabled_without_a_matching_bat() {
        let execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, true),
            ..TestExecutionState::default()
        };
        let mut page_table_access = TestPageTableAccess::default();

        assert_eq!(
            translate_instruction_effective_address(&execution_state, 0x8000_3400, &mut page_table_access).unwrap(),
            0x8000_3400
        );
        assert_eq!(
            translate_data_read_effective_address(&execution_state, 0x8000_3200, &mut page_table_access).unwrap(),
            0x8000_3200
        );
        assert_eq!(
            translate_data_write_effective_address(&execution_state, 0x8000_3204, &mut page_table_access).unwrap(),
            0x8000_3204
        );
    }

    #[test]
    fn translates_relocated_addresses_through_primary_page_table_entries() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, true),
            sdr1: 0x0001_0000,
            ..TestExecutionState::default()
        };
        execution_state.segment_registers[9] = page_translation_segment_register(false, false, false, 0x12345);
        let mut page_table_access = TestPageTableAccess::from_word_entries(hashed_page_table_entries(
            execution_state.sdr1,
            0x9000_3200,
            execution_state.segment_registers[9],
            false,
            0x0000_7000,
            0b10,
        ));

        assert_eq!(
            translate_instruction_effective_address(&execution_state, 0x9000_3400, &mut page_table_access).unwrap(),
            0x0000_7400
        );
        assert_eq!(
            translate_data_read_effective_address(&execution_state, 0x9000_3200, &mut page_table_access).unwrap(),
            0x0000_7200
        );
        assert_eq!(
            translate_data_write_effective_address(&execution_state, 0x9000_3204, &mut page_table_access).unwrap(),
            0x0000_7204
        );
        assert_eq!(
            read_test_word(
                &page_table_access.word_entries,
                primary_page_table_entry_group_address(execution_state.sdr1, 0x9000_3200, execution_state.segment_registers[9]) + 4
            )
            .unwrap(),
            (0x0000_7000 & POWERPC_PAGE_TABLE_ENTRY_WORD_1_PHYSICAL_PAGE_NUMBER_MASK)
                | POWERPC_PAGE_TABLE_ENTRY_WORD_1_REFERENCED_BIT
                | POWERPC_PAGE_TABLE_ENTRY_WORD_1_CHANGED_BIT
                | 0b10
        );
    }

    #[test]
    fn falls_back_to_secondary_page_table_entries_when_the_primary_group_misses() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, false),
            sdr1: 0x0001_0000,
            ..TestExecutionState::default()
        };
        execution_state.segment_registers[10] = page_translation_segment_register(false, false, false, 0x00CAFE);
        let mut page_table_access = TestPageTableAccess::from_word_entries(hashed_page_table_entries(
            execution_state.sdr1,
            0xA000_1234,
            execution_state.segment_registers[10],
            true,
            0x0000_5000,
            0b10,
        ));

        assert_eq!(
            translate_instruction_effective_address(&execution_state, 0xA000_1234, &mut page_table_access).unwrap(),
            0x0000_5234
        );
    }

    #[test]
    fn reports_instruction_protection_faults_for_no_execute_segments_after_a_page_table_hit() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, false),
            sdr1: 0x0001_0000,
            ..TestExecutionState::default()
        };
        execution_state.segment_registers[9] = page_translation_segment_register(false, false, true, 0x12345);
        let mut page_table_access = TestPageTableAccess::from_word_entries(hashed_page_table_entries(
            execution_state.sdr1,
            0x9000_3400,
            execution_state.segment_registers[9],
            false,
            0x0000_7000,
            0b10,
        ));

        let translation_error = try_translate_instruction_effective_address(&execution_state, 0x9000_3400, &mut page_table_access).unwrap_err();

        assert!(matches!(
            translation_error,
            PowerPcAddressTranslationError::Fault(PowerPcAddressTranslationFault::InstructionProtectionFault {
                effective_address: 0x9000_3400,
            })
        ));
    }

    #[test]
    fn reports_data_protection_faults_when_page_keys_and_protection_bits_disallow_writes() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, true),
            sdr1: 0x0001_0000,
            ..TestExecutionState::default()
        };
        execution_state.segment_registers[9] = page_translation_segment_register(true, false, false, 0x12345);
        let mut page_table_access = TestPageTableAccess::from_word_entries(hashed_page_table_entries(
            execution_state.sdr1,
            0x9000_3200,
            execution_state.segment_registers[9],
            false,
            0x0000_7000,
            0b01,
        ));

        let translation_error = try_translate_data_write_effective_address(&execution_state, 0x9000_3200, &mut page_table_access).unwrap_err();

        assert!(matches!(
            translation_error,
            PowerPcAddressTranslationError::Fault(PowerPcAddressTranslationFault::DataProtectionFault {
                effective_address: 0x9000_3200,
                is_write: true,
            })
        ));
    }

    #[test]
    fn rejects_direct_store_segment_registers_during_page_translation() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, false),
            sdr1: 0x0001_0000,
            ..TestExecutionState::default()
        };
        execution_state.segment_registers[9] = 0x8000_0000;
        let mut page_table_access = TestPageTableAccess::default();

        let translation_error = translate_instruction_effective_address(&execution_state, 0x9000_3400, &mut page_table_access).unwrap_err();

        assert_eq!(
            translation_error.message(),
            "test powerpc interpreter does not yet support page translation through direct-store segment register 9 value 0x80000000"
        );
    }

    #[test]
    fn rejects_sdr1_hash_table_masks_that_are_not_contiguous_low_bits() {
        let mut execution_state = TestExecutionState {
            machine_state_register: MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, true, false),
            sdr1: 0x0001_0005,
            ..TestExecutionState::default()
        };
        execution_state.segment_registers[9] = page_translation_segment_register(false, false, false, 0x12345);
        let mut page_table_access = TestPageTableAccess::default();

        let translation_error = translate_instruction_effective_address(&execution_state, 0x9000_3400, &mut page_table_access).unwrap_err();

        assert_eq!(
            translation_error.message(),
            "test powerpc interpreter has unsupported SDR1 HTABMASK 0b000000101 in SDR1 value 0x00010005"
        );
    }

    const fn bat_upper_register(
        effective_base_address: u32,
        block_length_mask: u32,
        supervisor_valid: bool,
        user_valid: bool,
    ) -> u32 {
        (effective_base_address & 0xFFFE_0000) | (block_length_mask << 2) | ((supervisor_valid as u32) << 1) | (user_valid as u32)
    }

    const fn bat_lower_register(
        physical_base_address: u32,
        protection_bits: u32,
    ) -> u32 {
        (physical_base_address & 0xFFFE_0000) | protection_bits
    }

    const fn page_translation_segment_register(
        supervisor_key: bool,
        user_key: bool,
        no_execute: bool,
        virtual_segment_id: u32,
    ) -> u32 {
        ((supervisor_key as u32) << 30)
            | ((user_key as u32) << 29)
            | ((no_execute as u32) << 28)
            | (virtual_segment_id & POWERPC_SEGMENT_REGISTER_VIRTUAL_SEGMENT_ID_MASK)
    }

    fn hashed_page_table_entries(
        sdr1: u32,
        effective_address: u32,
        segment_register_value: u32,
        uses_secondary_hash: bool,
        physical_base_address: u32,
        page_protection_bits: u32,
    ) -> Vec<(u32, u32)> {
        let virtual_segment_id = segment_register_value & POWERPC_SEGMENT_REGISTER_VIRTUAL_SEGMENT_ID_MASK;
        let page_index = (effective_address >> 12) & POWERPC_PAGE_INDEX_MASK;
        let primary_hash = ((virtual_segment_id & POWERPC_PRIMARY_HASH_MASK) ^ page_index) & POWERPC_PRIMARY_HASH_MASK;
        let hash_value = if uses_secondary_hash {
            (!primary_hash) & POWERPC_PRIMARY_HASH_MASK
        } else {
            primary_hash
        };
        let page_table_entry_group_index_mask = ((sdr1 & POWERPC_SDR1_HASH_TABLE_MASK_MASK) << 10) | 0x3FF;
        let page_table_entry_group_address = (sdr1 & POWERPC_SDR1_HASH_TABLE_ORIGIN_MASK) | ((hash_value & page_table_entry_group_index_mask) << 6);
        let abbreviated_page_index = (page_index >> 10) & POWERPC_ABBREVIATED_PAGE_INDEX_MASK;

        vec![
            (
                page_table_entry_group_address,
                POWERPC_PAGE_TABLE_ENTRY_WORD_0_VALID_BIT
                    | ((virtual_segment_id & POWERPC_SEGMENT_REGISTER_VIRTUAL_SEGMENT_ID_MASK) << 7)
                    | ((uses_secondary_hash as u32) << 6)
                    | abbreviated_page_index,
            ),
            (
                page_table_entry_group_address + 4,
                (physical_base_address & POWERPC_PAGE_TABLE_ENTRY_WORD_1_PHYSICAL_PAGE_NUMBER_MASK) | page_protection_bits,
            ),
        ]
    }

    fn read_test_word(
        word_entries: &[(u32, u32)],
        address: u32,
    ) -> Result<u32, DolrusError> {
        Ok(word_entries
            .iter()
            .find(|(entry_address, _)| *entry_address == address)
            .map(|(_, word_value)| *word_value)
            .unwrap_or(0))
    }

    fn write_test_word(
        word_entries: &mut Vec<(u32, u32)>,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        if let Some((_, word_value)) = word_entries
            .iter_mut()
            .find(|(entry_address, _)| *entry_address == address)
        {
            *word_value = value;
            return Ok(());
        }

        word_entries.push((address, value));
        Ok(())
    }

    fn primary_page_table_entry_group_address(
        sdr1: u32,
        effective_address: u32,
        segment_register_value: u32,
    ) -> u32 {
        let virtual_segment_id = segment_register_value & POWERPC_SEGMENT_REGISTER_VIRTUAL_SEGMENT_ID_MASK;
        let page_index = (effective_address >> 12) & POWERPC_PAGE_INDEX_MASK;
        let primary_hash = ((virtual_segment_id & POWERPC_PRIMARY_HASH_MASK) ^ page_index) & POWERPC_PRIMARY_HASH_MASK;
        let page_table_entry_group_index_mask = ((sdr1 & POWERPC_SDR1_HASH_TABLE_MASK_MASK) << 10) | 0x3FF;
        (sdr1 & POWERPC_SDR1_HASH_TABLE_ORIGIN_MASK) | ((primary_hash & page_table_entry_group_index_mask) << 6)
    }
}
