use emulation_arm_core::ArmPrivilegeMode;

use crate::GbaMachine;

pub(super) const GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS: u32 = 0x0E00_FFB0;
pub(super) const GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS: u32 = 0x0E00_FFB1;
pub(super) const GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS: u32 = 0x0E00_FFB2;

pub(super) fn provision_e_reader_test_cartridge(machine: &mut GbaMachine) {
    machine
        .load_cartridge_rom_bytes(&build_test_e_reader_cartridge_rom())
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
}

pub(super) fn step_until_irq_is_serviced(machine: &mut GbaMachine) {
    for _step_index in 0..16 {
        machine.step(1).unwrap();
        if machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap()
            == ArmPrivilegeMode::Irq
        {
            return;
        }
    }

    panic!("expected the machine to service the pending IRQ within the bounded step budget");
}

fn build_test_e_reader_cartridge_rom() -> Vec<u8> {
    let mut rom_bytes = vec![0xFF; 0x0002_0000];

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"E-READER\0\0\0\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"PSAE");
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00B3] = 0x00;
    rom_bytes[0x00B4] = 0x00;
    rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
    rom_bytes[0x00BC] = 3;
    rom_bytes[0x00BD] = compute_test_cartridge_header_checksum(&rom_bytes);
    rom_bytes[0x0100..0x0109].copy_from_slice(b"FLASH1M_V");

    rom_bytes
}

fn compute_test_cartridge_header_checksum(rom_bytes: &[u8]) -> u8 {
    let header_sum = rom_bytes[0x00A0..=0x00BC]
        .iter()
        .fold(0u8, |running_sum, byte_value| running_sum.wrapping_add(*byte_value));

    0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
}
