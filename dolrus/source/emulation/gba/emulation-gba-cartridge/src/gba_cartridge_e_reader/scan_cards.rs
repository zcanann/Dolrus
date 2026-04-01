use super::*;

impl GbaCartridgeEReader {
    pub(crate) fn queue_scan_card(
        &mut self,
        scanline_blocks: Vec<[u16; EREADER_BLOCK_WORD_COUNT]>,
    ) {
        self.queued_scan_cards.push_back(scanline_blocks);
    }

    pub(crate) fn queue_scan_card_bytes(
        &mut self,
        scan_card_bytes: &[u8],
    ) {
        self.queue_scan_card(build_scanline_blocks_from_bytes(scan_card_bytes));
    }

    pub(crate) fn queued_scan_card_count(&self) -> usize {
        self.queued_scan_cards.len()
    }

    pub(super) fn read_scanline_block(&mut self) -> GbaCartridgeGamePakInterruptRequest {
        if let Some(scanline_block) = self
            .active_scan_card_blocks
            .get(self.next_active_scanline_block_index)
            .copied()
        {
            self.data_words = scanline_block;
            self.current_scanline_block_loaded = true;
            self.next_active_scanline_block_index += 1;
        } else {
            self.data_words = [0; EREADER_BLOCK_WORD_COUNT];
            self.current_scanline_block_loaded = false;
        }
        self.register_control1 |= EREADER_CONTROL1_SCANLINE_MASK;
        if !control_bit_is_set(self.register_control0, EREADER_CONTROL0_LED_ENABLE_MASK) {
            return GbaCartridgeGamePakInterruptRequest::none();
        }

        let additional_irq_entry_delay_cycles = u32::from(self.register_led).saturating_mul(2).min(0x4000);
        GbaCartridgeGamePakInterruptRequest::requested_with_additional_irq_entry_delay_cycles(additional_irq_entry_delay_cycles)
    }

    pub(super) fn prepare_scan_card_for_scan_start(&mut self) {
        if self.scan_x > 0 {
            self.activate_next_scan_card();
            return;
        }

        if self.active_scan_card_blocks.is_empty() {
            self.activate_next_scan_card();
            return;
        }

        self.next_active_scanline_block_index = 0;
    }

    fn activate_next_scan_card(&mut self) {
        if let Some(next_scan_card) = self.queued_scan_cards.pop_front() {
            self.active_scan_card_blocks = next_scan_card;
            self.next_active_scanline_block_index = 0;
            self.activated_scan_card_count = self.activated_scan_card_count.saturating_add(1);
        } else {
            self.active_scan_card_blocks.clear();
            self.next_active_scanline_block_index = 0;
            self.activated_scan_card_count = 0;
        }
    }
}

fn build_scanline_blocks_from_bytes(scan_card_bytes: &[u8]) -> Vec<[u16; EREADER_BLOCK_WORD_COUNT]> {
    let mut scanline_blocks = Vec::with_capacity(scan_card_bytes.len().div_ceil(EREADER_BLOCK_BYTE_COUNT));

    for block_bytes in scan_card_bytes.chunks(EREADER_BLOCK_BYTE_COUNT) {
        let mut scanline_block = [0; EREADER_BLOCK_WORD_COUNT];
        for (word_index, word_bytes) in block_bytes.chunks(2).enumerate() {
            let low_byte = word_bytes[0];
            let high_byte = word_bytes.get(1).copied().unwrap_or(0);
            scanline_block[word_index] = u16::from_le_bytes([low_byte, high_byte]);
        }

        scanline_blocks.push(scanline_block);
    }

    scanline_blocks
}
