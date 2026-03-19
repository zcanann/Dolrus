use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

use super::super::super::GbaMachine;
use super::{GBA_BIOS_BYTE_COUNT, build_test_cartridge_rom, write_halfword, write_waitcnt, write_word};

const GBA_GAME_PAK_ROM_BASE_ADDRESS: u32 = 0x0800_0000;

pub(super) struct GamePakTestMachineMemoryWrites {
    game_pak_rom_byte_count: usize,
    halfword_writes: Vec<(u32, u16)>,
    word_writes: Vec<(u32, u32)>,
}

impl GamePakTestMachineMemoryWrites {
    pub(super) fn new(game_pak_rom_byte_count: usize) -> Self {
        Self {
            game_pak_rom_byte_count,
            halfword_writes: Vec::new(),
            word_writes: Vec::new(),
        }
    }

    pub(super) fn push_halfword(
        &mut self,
        address: u32,
        value: u16,
    ) {
        self.halfword_writes.push((address, value));
    }

    pub(super) fn push_word(
        &mut self,
        address: u32,
        value: u32,
    ) {
        self.word_writes.push((address, value));
    }

    pub(super) fn queue_halfword_write(
        &mut self,
        rom_bytes: &mut [u8],
        address: u32,
        value: u16,
    ) {
        if let Some(rom_offset) = self.game_pak_rom_offset(address, 2) {
            rom_bytes[rom_offset..rom_offset + 2].copy_from_slice(&value.to_le_bytes());
        } else {
            self.push_halfword(address, value);
        }
    }

    pub(super) fn queue_word_write(
        &mut self,
        rom_bytes: &mut [u8],
        address: u32,
        value: u32,
    ) {
        if let Some(rom_offset) = self.game_pak_rom_offset(address, 4) {
            rom_bytes[rom_offset..rom_offset + 4].copy_from_slice(&value.to_le_bytes());
        } else {
            self.push_word(address, value);
        }
    }

    fn game_pak_rom_offset(
        &self,
        address: u32,
        write_byte_count: usize,
    ) -> Option<usize> {
        let rom_offset = usize::try_from(address.checked_sub(GBA_GAME_PAK_ROM_BASE_ADDRESS)?).ok()?;
        let write_end_offset = rom_offset.checked_add(write_byte_count)?;

        (write_end_offset <= self.game_pak_rom_byte_count).then_some(rom_offset)
    }

    fn apply_to_machine(
        self,
        machine: &mut GbaMachine,
    ) {
        for (address, value) in self.halfword_writes {
            write_halfword(machine, address, value);
        }
        for (address, value) in self.word_writes {
            write_word(machine, address, value);
        }
    }
}

pub(super) fn skip_bios_load(_: &mut [u8]) -> bool {
    false
}

pub(super) fn no_register_file_setup(_: &mut ArmRegisterFile) -> Result<(), DolrusError> {
    Ok(())
}

pub(super) fn configure_thumb_execution_mode(register_file: &mut ArmRegisterFile) -> Result<(), DolrusError> {
    let mut program_status_register = register_file.program_status_register();
    program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
    register_file.apply_cpsr(program_status_register)
}

pub(super) fn build_game_pak_test_machine_with_rom_setup<ConfigureRom, ConfigureBios, ConfigureRegisterFile>(
    waitcnt: u16,
    instruction_address: u32,
    program_counter_prefetch_offset: u32,
    rom_byte_count: usize,
    configure_rom: ConfigureRom,
    configure_bios: ConfigureBios,
    machine_word_writes: &[(u32, u32)],
    register_writes: &[(usize, u32)],
    configure_register_file: ConfigureRegisterFile,
) -> GbaMachine
where
    ConfigureRom: FnOnce(&mut [u8], &mut GamePakTestMachineMemoryWrites),
    ConfigureBios: FnOnce(&mut [u8]) -> bool,
    ConfigureRegisterFile: FnOnce(&mut ArmRegisterFile) -> Result<(), DolrusError>,
{
    let mut machine = GbaMachine::new().unwrap();
    let mut bios_bytes = vec![0u8; GBA_BIOS_BYTE_COUNT];
    if configure_bios(&mut bios_bytes) {
        machine.load_bios_bytes(&bios_bytes).unwrap();
    }

    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    let mut memory_writes = GamePakTestMachineMemoryWrites::new(rom_byte_count);
    configure_rom(&mut rom_bytes, &mut memory_writes);
    for (write_address, write_value) in machine_word_writes {
        memory_writes.push_word(*write_address, *write_value);
    }
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    memory_writes.apply_to_machine(&mut machine);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            configure_register_file(register_file)?;
            for (register_index, value) in register_writes {
                register_file.write_register(*register_index, *value)?;
            }
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + program_counter_prefetch_offset)
        })
        .unwrap();

    machine
}
