use emulation_powerpc_interpreter::PowerPcMainRamCaptureAddressRange;
use emulation_wii_loader::WiiPartitionDecryptionKeys;

const DEFAULT_MAX_APPLOADER_CALLBACK_INSTRUCTION_COUNT: u64 = 0x100;
const DEFAULT_MAIN_DOL_INSTRUCTION_COUNT: u64 = 1;
const DEFAULT_MAIN_DOL_TRACE_INSTRUCTION_COUNT: u64 = 0;
const DEFAULT_MAIN_DOL_READ_CAPTURE_LIMIT: u64 = 0;
const DEFAULT_MAIN_DOL_WRITE_CAPTURE_LIMIT: u64 = 0;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct HeadlessGcWiiDiscMainDolStepRequest {
    disc_file_path: String,
    gamecube_ipl_file_path: Option<String>,
    maximum_apploader_callback_instruction_count: u64,
    main_dol_instruction_count: u64,
    main_dol_trace_instruction_count: u64,
    main_dol_read_capture_limit: u64,
    main_dol_write_capture_limit: u64,
    main_dol_capture_address_range: Option<PowerPcMainRamCaptureAddressRange>,
    launch_capture_json_file_path: Option<String>,
    wii_partition_decryption_keys: WiiPartitionDecryptionKeys,
}

impl HeadlessGcWiiDiscMainDolStepRequest {
    pub(crate) fn new(disc_file_path: String) -> Self {
        Self {
            disc_file_path,
            gamecube_ipl_file_path: None,
            maximum_apploader_callback_instruction_count: DEFAULT_MAX_APPLOADER_CALLBACK_INSTRUCTION_COUNT,
            main_dol_instruction_count: DEFAULT_MAIN_DOL_INSTRUCTION_COUNT,
            main_dol_trace_instruction_count: DEFAULT_MAIN_DOL_TRACE_INSTRUCTION_COUNT,
            main_dol_read_capture_limit: DEFAULT_MAIN_DOL_READ_CAPTURE_LIMIT,
            main_dol_write_capture_limit: DEFAULT_MAIN_DOL_WRITE_CAPTURE_LIMIT,
            main_dol_capture_address_range: None,
            launch_capture_json_file_path: None,
            wii_partition_decryption_keys: WiiPartitionDecryptionKeys::new(),
        }
    }

    pub(crate) fn with_gamecube_ipl_file_path(
        mut self,
        gamecube_ipl_file_path: String,
    ) -> Self {
        self.gamecube_ipl_file_path = Some(gamecube_ipl_file_path);
        self
    }

    pub(crate) fn with_maximum_apploader_callback_instruction_count(
        mut self,
        maximum_apploader_callback_instruction_count: u64,
    ) -> Self {
        self.maximum_apploader_callback_instruction_count = maximum_apploader_callback_instruction_count;
        self
    }

    pub(crate) fn with_main_dol_instruction_count(
        mut self,
        main_dol_instruction_count: u64,
    ) -> Self {
        self.main_dol_instruction_count = main_dol_instruction_count;
        self
    }

    pub(crate) fn with_main_dol_trace_instruction_count(
        mut self,
        main_dol_trace_instruction_count: u64,
    ) -> Self {
        self.main_dol_trace_instruction_count = main_dol_trace_instruction_count;
        self
    }

    pub(crate) fn with_main_dol_read_capture_limit(
        mut self,
        main_dol_read_capture_limit: u64,
    ) -> Self {
        self.main_dol_read_capture_limit = main_dol_read_capture_limit;
        self
    }

    pub(crate) fn with_main_dol_write_capture_limit(
        mut self,
        main_dol_write_capture_limit: u64,
    ) -> Self {
        self.main_dol_write_capture_limit = main_dol_write_capture_limit;
        self
    }

    pub(crate) fn with_main_dol_capture_address_range(
        mut self,
        start_address: u32,
        end_address_exclusive: u32,
    ) -> Self {
        self.main_dol_capture_address_range = Some(PowerPcMainRamCaptureAddressRange::new(start_address, end_address_exclusive));
        self
    }

    pub(crate) fn with_launch_capture_json_file_path(
        mut self,
        launch_capture_json_file_path: String,
    ) -> Self {
        self.launch_capture_json_file_path = Some(launch_capture_json_file_path);
        self
    }

    pub(crate) fn with_wii_common_key(
        mut self,
        common_key_index: u8,
        common_key_bytes: [u8; 16],
    ) -> Self {
        self.wii_partition_decryption_keys = self
            .wii_partition_decryption_keys
            .clone()
            .with_common_key(common_key_index, common_key_bytes);
        self
    }

    pub(crate) fn disc_file_path(&self) -> &str {
        &self.disc_file_path
    }

    pub(crate) fn gamecube_ipl_file_path(&self) -> Option<&str> {
        self.gamecube_ipl_file_path.as_deref()
    }

    pub(crate) const fn maximum_apploader_callback_instruction_count(&self) -> u64 {
        self.maximum_apploader_callback_instruction_count
    }

    pub(crate) const fn main_dol_instruction_count(&self) -> u64 {
        self.main_dol_instruction_count
    }

    pub(crate) const fn main_dol_trace_instruction_count(&self) -> u64 {
        self.main_dol_trace_instruction_count
    }

    pub(crate) const fn main_dol_read_capture_limit(&self) -> u64 {
        self.main_dol_read_capture_limit
    }

    pub(crate) const fn main_dol_write_capture_limit(&self) -> u64 {
        self.main_dol_write_capture_limit
    }

    pub(crate) const fn main_dol_capture_address_range(&self) -> Option<PowerPcMainRamCaptureAddressRange> {
        self.main_dol_capture_address_range
    }

    pub(crate) fn launch_capture_json_file_path(&self) -> Option<&str> {
        self.launch_capture_json_file_path.as_deref()
    }

    pub(crate) fn wii_partition_decryption_keys(&self) -> &WiiPartitionDecryptionKeys {
        &self.wii_partition_decryption_keys
    }
}
