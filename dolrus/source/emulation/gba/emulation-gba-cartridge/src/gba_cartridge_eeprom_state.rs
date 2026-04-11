#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaCartridgeEepromState {
    command: GbaCartridgeEepromCommandState,
    busy: bool,
    settle_remaining_cycles: u32,
    read_bits_remaining: i8,
    read_bit_address: u32,
    write_bit_address: u32,
    storage_byte_count: usize,
}

impl GbaCartridgeEepromState {
    pub const fn new(
        command: GbaCartridgeEepromCommandState,
        busy: bool,
        settle_remaining_cycles: u32,
        read_bits_remaining: i8,
        read_bit_address: u32,
        write_bit_address: u32,
        storage_byte_count: usize,
    ) -> Self {
        Self {
            command,
            busy,
            settle_remaining_cycles,
            read_bits_remaining,
            read_bit_address,
            write_bit_address,
            storage_byte_count,
        }
    }

    pub const fn command(&self) -> GbaCartridgeEepromCommandState {
        self.command
    }

    pub const fn busy(&self) -> bool {
        self.busy
    }

    pub const fn settle_remaining_cycles(&self) -> u32 {
        self.settle_remaining_cycles
    }

    pub const fn read_bits_remaining(&self) -> i8 {
        self.read_bits_remaining
    }

    pub const fn read_bit_address(&self) -> u32 {
        self.read_bit_address
    }

    pub const fn write_bit_address(&self) -> u32 {
        self.write_bit_address
    }

    pub const fn storage_byte_count(&self) -> usize {
        self.storage_byte_count
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaCartridgeEepromCommandState {
    None,
    Pending,
    Write,
    ReadPending,
    Read,
}
