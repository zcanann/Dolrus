use common_errors::DolrusError;

use super::WiiMachine;
use super::wii_machine_bootstrap_disc_partition_handoff::{
    read_bootstrap_disc_partition_handoff_from_low_memory_values, validate_bootstrap_disc_partition_handoff_matches_retained_state,
};
use super::wii_machine_bootstrap_file_system_table::{
    read_bootstrap_file_system_table_layout_from_low_memory_word_values, validate_bootstrap_file_system_table_layout_matches_retained_state,
};
use super::wii_machine_bootstrap_low_memory::{
    WII_MACHINE_APPLOADER_STATE_WORD_ADDRESS, WII_MACHINE_ARENA_HIGH_WORD_ADDRESS, WII_MACHINE_ARENA_LOW_WORD_ADDRESS, WII_MACHINE_BOARD_MODEL_WORD_ADDRESS,
    WII_MACHINE_BOOT_FLAGS_WORD_ADDRESS, WII_MACHINE_BOOT_PROGRAM_START_WORD_ADDRESS, WII_MACHINE_BOOT_PROGRAM_VERSION_HALFWORD_ADDRESS,
    WII_MACHINE_BOOTED_FROM_BOOTROM_MAGIC_WORD_ADDRESS, WII_MACHINE_BUS_CLOCK_WORD_ADDRESS, WII_MACHINE_CONSOLE_TYPE_HALFWORD_ADDRESS,
    WII_MACHINE_CPU_CLOCK_WORD_ADDRESS, WII_MACHINE_DISC_ID_ADDRESS, WII_MACHINE_EXI_WORD_0_ADDRESS, WII_MACHINE_EXI_WORD_1_ADDRESS,
    WII_MACHINE_FILE_SYSTEM_TABLE_MAXIMUM_SIZE_WORD_ADDRESS, WII_MACHINE_FILE_SYSTEM_TABLE_START_WORD_ADDRESS, WII_MACHINE_GAME_ID_POINTER_WORD_ADDRESS,
    WII_MACHINE_MEM1_SIZE_WORD_ADDRESS, WII_MACHINE_OS_INIT_BYTE_ADDRESS, WII_MACHINE_PAD_INIT_HALFWORD_ADDRESS, WII_MACHINE_PARTITION_OFFSET_WORD_ADDRESS,
    WII_MACHINE_PARTITION_TYPE_WORD_ADDRESS, WII_MACHINE_RUNNING_GAME_ID_WORD_ADDRESS, WII_MACHINE_SIMULATED_MEM1_SIZE_WORD_ADDRESS,
    WII_MACHINE_THREAD_INIT_WORD_ADDRESS, WII_MACHINE_TIME_WORD_ADDRESS, WII_MACHINE_TV_MODE_WORD_ADDRESS, WII_MACHINE_UNKNOWN_BOOT_WORD_ADDRESS,
};
use super::wii_machine_bootstrap_system_configuration::{
    read_bootstrap_system_configuration_from_low_memory_values, validate_bootstrap_system_configuration_matches_retained_state,
};
use crate::{WiiBootstrapDiscPartitionHandoff, WiiBootstrapFileSystemTableLayout, WiiBootstrapSystemConfiguration};

impl WiiMachine {
    pub(crate) fn read_bootstrap_disc_partition_handoff(&self) -> Result<WiiBootstrapDiscPartitionHandoff, DolrusError> {
        let disc_id_bytes: [u8; 6] = self
            .main_ram
            .read_bytes(WII_MACHINE_DISC_ID_ADDRESS, 6)?
            .try_into()
            .map_err(|_| DolrusError::new("wii machine could not read the 6-byte disc id from low memory"))?;
        let running_game_id_bytes: [u8; 4] = self
            .main_ram
            .read_bytes(WII_MACHINE_RUNNING_GAME_ID_WORD_ADDRESS, 4)?
            .try_into()
            .map_err(|_| DolrusError::new("wii machine could not read the 4-byte running game id from low memory"))?;
        let game_id_pointer_address = self.read_main_ram_u32(WII_MACHINE_GAME_ID_POINTER_WORD_ADDRESS)?;
        let partition_type_word_value = self.read_main_ram_u32(WII_MACHINE_PARTITION_TYPE_WORD_ADDRESS)?;
        let partition_word_offset = self.read_main_ram_u32(WII_MACHINE_PARTITION_OFFSET_WORD_ADDRESS)?;

        read_bootstrap_disc_partition_handoff_from_low_memory_values(
            disc_id_bytes,
            running_game_id_bytes,
            game_id_pointer_address,
            partition_type_word_value,
            partition_word_offset,
        )
        .and_then(|handoff| validate_bootstrap_disc_partition_handoff_matches_retained_state(handoff, self.retained_bootstrap_disc_partition_handoff))
    }

    pub(crate) fn read_bootstrap_file_system_table_layout(&self) -> Result<Option<WiiBootstrapFileSystemTableLayout>, DolrusError> {
        let arena_high_word_value = self.read_main_ram_u32(WII_MACHINE_ARENA_HIGH_WORD_ADDRESS)?;
        let file_system_table_start_word_value = self.read_main_ram_u32(WII_MACHINE_FILE_SYSTEM_TABLE_START_WORD_ADDRESS)?;
        let file_system_table_maximum_size_word_value = self.read_main_ram_u32(WII_MACHINE_FILE_SYSTEM_TABLE_MAXIMUM_SIZE_WORD_ADDRESS)?;

        read_bootstrap_file_system_table_layout_from_low_memory_word_values(
            arena_high_word_value,
            file_system_table_start_word_value,
            file_system_table_maximum_size_word_value,
        )
        .and_then(|layout| validate_bootstrap_file_system_table_layout_matches_retained_state(layout, self.retained_bootstrap_file_system_table_layout))
    }

    pub(crate) fn read_bootstrap_system_configuration(&self) -> Result<WiiBootstrapSystemConfiguration, DolrusError> {
        read_bootstrap_system_configuration_from_low_memory_values(
            self.read_main_ram_u32(WII_MACHINE_BOOTED_FROM_BOOTROM_MAGIC_WORD_ADDRESS)?,
            self.read_main_ram_u32(WII_MACHINE_BOOT_FLAGS_WORD_ADDRESS)?,
            self.read_main_ram_u32(WII_MACHINE_MEM1_SIZE_WORD_ADDRESS)?,
            self.read_main_ram_u32(WII_MACHINE_BOARD_MODEL_WORD_ADDRESS)?,
            self.read_main_ram_u32(WII_MACHINE_ARENA_LOW_WORD_ADDRESS)?,
            self.read_main_ram_u32(WII_MACHINE_TV_MODE_WORD_ADDRESS)?,
            self.read_main_ram_u32(WII_MACHINE_THREAD_INIT_WORD_ADDRESS)?,
            self.read_main_ram_u32(WII_MACHINE_SIMULATED_MEM1_SIZE_WORD_ADDRESS)?,
            self.read_main_ram_u32(WII_MACHINE_BOOT_PROGRAM_START_WORD_ADDRESS)?,
            self.read_main_ram_u32(WII_MACHINE_BUS_CLOCK_WORD_ADDRESS)?,
            self.read_main_ram_u32(WII_MACHINE_CPU_CLOCK_WORD_ADDRESS)?,
            self.read_main_ram_u32(WII_MACHINE_EXI_WORD_0_ADDRESS)?,
            self.read_main_ram_u32(WII_MACHINE_EXI_WORD_1_ADDRESS)?,
            self.read_main_ram_u32(WII_MACHINE_UNKNOWN_BOOT_WORD_ADDRESS)?,
            self.read_main_ram_u32(WII_MACHINE_TIME_WORD_ADDRESS)?,
            self.read_main_ram_u32(WII_MACHINE_APPLOADER_STATE_WORD_ADDRESS)?,
            self.read_main_ram_u16(WII_MACHINE_PAD_INIT_HALFWORD_ADDRESS)?,
            self.read_main_ram_u16(WII_MACHINE_CONSOLE_TYPE_HALFWORD_ADDRESS)?,
            self.read_main_ram_u8(WII_MACHINE_OS_INIT_BYTE_ADDRESS)?,
            self.read_main_ram_u16(WII_MACHINE_BOOT_PROGRAM_VERSION_HALFWORD_ADDRESS)?,
        )
        .and_then(|configuration| validate_bootstrap_system_configuration_matches_retained_state(configuration, self.retained_bootstrap_system_configuration))
    }
}
