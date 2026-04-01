#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaCartridgeEReaderScanStatus {
    scan_enabled: bool,
    scan_x: u16,
    scan_y: u16,
    configured_scan_height: u16,
    current_scanline_block_loaded: bool,
    activated_scan_card_count: usize,
    queued_scan_card_count: usize,
    active_scan_card_scanline_block_count: usize,
    remaining_scanline_block_count: usize,
}

impl GbaCartridgeEReaderScanStatus {
    pub const fn new(
        scan_enabled: bool,
        scan_x: u16,
        scan_y: u16,
        configured_scan_height: u16,
        current_scanline_block_loaded: bool,
        activated_scan_card_count: usize,
        queued_scan_card_count: usize,
        active_scan_card_scanline_block_count: usize,
        remaining_scanline_block_count: usize,
    ) -> Self {
        Self {
            scan_enabled,
            scan_x,
            scan_y,
            configured_scan_height,
            current_scanline_block_loaded,
            activated_scan_card_count,
            queued_scan_card_count,
            active_scan_card_scanline_block_count,
            remaining_scanline_block_count,
        }
    }

    pub const fn scan_enabled(&self) -> bool {
        self.scan_enabled
    }

    pub const fn scan_x(&self) -> u16 {
        self.scan_x
    }

    pub const fn scan_y(&self) -> u16 {
        self.scan_y
    }

    pub const fn configured_scan_height(&self) -> u16 {
        self.configured_scan_height
    }

    pub const fn current_scanline_block_loaded(&self) -> bool {
        self.current_scanline_block_loaded
    }

    pub const fn activated_scan_card_count(&self) -> usize {
        self.activated_scan_card_count
    }

    pub const fn queued_scan_card_count(&self) -> usize {
        self.queued_scan_card_count
    }

    pub const fn active_scan_card_scanline_block_count(&self) -> usize {
        self.active_scan_card_scanline_block_count
    }

    pub const fn remaining_scanline_block_count(&self) -> usize {
        self.remaining_scanline_block_count
    }
}
