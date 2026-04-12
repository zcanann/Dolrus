use crate::WiiApploaderLoadMetadata;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiDecryptedPartitionBootMetadata {
    main_dol_offset_bytes: u64,
    main_dol_absolute_offset_bytes: u64,
    fst_offset_bytes: u64,
    fst_absolute_offset_bytes: u64,
    fst_size_bytes: u32,
    fst_maximum_size_bytes: u32,
    apploader: WiiApploaderLoadMetadata,
}

impl WiiDecryptedPartitionBootMetadata {
    pub(crate) const fn new(
        main_dol_offset_bytes: u64,
        main_dol_absolute_offset_bytes: u64,
        fst_offset_bytes: u64,
        fst_absolute_offset_bytes: u64,
        fst_size_bytes: u32,
        fst_maximum_size_bytes: u32,
        apploader: WiiApploaderLoadMetadata,
    ) -> Self {
        Self {
            main_dol_offset_bytes,
            main_dol_absolute_offset_bytes,
            fst_offset_bytes,
            fst_absolute_offset_bytes,
            fst_size_bytes,
            fst_maximum_size_bytes,
            apploader,
        }
    }

    pub const fn main_dol_offset_bytes(self) -> u64 {
        self.main_dol_offset_bytes
    }

    pub const fn main_dol_absolute_offset_bytes(self) -> u64 {
        self.main_dol_absolute_offset_bytes
    }

    pub const fn fst_offset_bytes(self) -> u64 {
        self.fst_offset_bytes
    }

    pub const fn fst_absolute_offset_bytes(self) -> u64 {
        self.fst_absolute_offset_bytes
    }

    pub const fn fst_size_bytes(self) -> u32 {
        self.fst_size_bytes
    }

    pub const fn fst_maximum_size_bytes(self) -> u32 {
        self.fst_maximum_size_bytes
    }

    pub const fn apploader(self) -> WiiApploaderLoadMetadata {
        self.apploader
    }

    pub const fn apploader_offset_bytes(self) -> u64 {
        self.apploader.offset_bytes()
    }

    pub const fn apploader_absolute_offset_bytes(self) -> u64 {
        self.apploader.absolute_offset_bytes()
    }

    pub const fn apploader_build_date_bytes(self) -> [u8; 16] {
        self.apploader.build_date_bytes()
    }

    pub fn apploader_build_date_text(self) -> String {
        self.apploader.build_date_text()
    }

    pub const fn apploader_entry_point_address(self) -> u32 {
        self.apploader.entry_point_address()
    }

    pub const fn apploader_code_size_bytes(self) -> u32 {
        self.apploader.code_size_bytes()
    }

    pub const fn apploader_trailer_size_bytes(self) -> u32 {
        self.apploader.trailer_size_bytes()
    }

    pub const fn apploader_total_byte_count(self) -> u64 {
        self.apploader.total_byte_count()
    }
}
