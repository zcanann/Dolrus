use common_errors::DolrusError;
use emulation_arm_core::ArmRegisterFile;
use emulation_arm_interpreter::should_execute_arm_opcode;
use emulation_gba_firmware::GbaFirmwareHleSoftwareInterrupt;

use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

pub(in crate::gba_machine) fn decode_hle_arm_software_interrupt(
    bios_loaded: bool,
    register_file: &ArmRegisterFile,
    opcode_bits: u32,
) -> Result<Option<GbaMachineHleSoftwareInterrupt>, DolrusError> {
    if bios_loaded || !should_execute_arm_opcode(opcode_bits, register_file.program_status_register()) {
        return Ok(None);
    }

    Ok(GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(opcode_bits)
        .map(|software_interrupt| map_firmware_hle_software_interrupt(software_interrupt, register_file)))
}

pub(in crate::gba_machine) fn decode_hle_thumb_software_interrupt(
    bios_loaded: bool,
    register_file: &ArmRegisterFile,
    opcode_bits: u16,
) -> Option<GbaMachineHleSoftwareInterrupt> {
    if bios_loaded {
        return None;
    }

    GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(opcode_bits)
        .map(|software_interrupt| map_firmware_hle_software_interrupt(software_interrupt, register_file))
}

fn map_firmware_hle_software_interrupt(
    software_interrupt: GbaFirmwareHleSoftwareInterrupt,
    register_file: &ArmRegisterFile,
) -> GbaMachineHleSoftwareInterrupt {
    match software_interrupt {
        GbaFirmwareHleSoftwareInterrupt::ArcTan => GbaMachineHleSoftwareInterrupt::ArcTan {
            input: register_file.read_register(0).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::ArcTan2 => GbaMachineHleSoftwareInterrupt::ArcTan2 {
            x: register_file.read_register(0).unwrap_or(0),
            y: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::BgAffineSet => GbaMachineHleSoftwareInterrupt::BgAffineSet {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
            transform_count: register_file.read_register(2).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::BitUnPack => GbaMachineHleSoftwareInterrupt::BitUnPack {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
            info_address: register_file.read_register(2).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::CustomHalt => GbaMachineHleSoftwareInterrupt::CustomHalt {
            halt_control: register_file.read_register(2).unwrap_or(0) as u8,
        },
        GbaFirmwareHleSoftwareInterrupt::CpuFastSet => GbaMachineHleSoftwareInterrupt::CpuFastSet {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
            control: register_file.read_register(2).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::CpuSet => GbaMachineHleSoftwareInterrupt::CpuSet {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
            control: register_file.read_register(2).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::Div => GbaMachineHleSoftwareInterrupt::Div {
            numerator: register_file.read_register(0).unwrap_or(0),
            denominator: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::DivArm => GbaMachineHleSoftwareInterrupt::DivArm {
            numerator: register_file.read_register(1).unwrap_or(0),
            denominator: register_file.read_register(0).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::Diff16BitUnFilter => GbaMachineHleSoftwareInterrupt::Diff16BitUnFilter {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::Diff8BitUnFilterVram => GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterVram {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::Diff8BitUnFilterWram => GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterWram {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::GetBiosChecksum => GbaMachineHleSoftwareInterrupt::GetBiosChecksum,
        GbaFirmwareHleSoftwareInterrupt::Halt => GbaMachineHleSoftwareInterrupt::Halt,
        GbaFirmwareHleSoftwareInterrupt::HuffUnComp => GbaMachineHleSoftwareInterrupt::HuffUnComp {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::IntrWait => GbaMachineHleSoftwareInterrupt::IntrWait {
            discard_existing: register_file.read_register(0).unwrap_or(0) != 0,
            interrupt_mask: register_file.read_register(1).unwrap_or(0) as u16,
        },
        GbaFirmwareHleSoftwareInterrupt::Lz77UnCompVram => GbaMachineHleSoftwareInterrupt::Lz77UnCompVram {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::Lz77UnCompWram => GbaMachineHleSoftwareInterrupt::Lz77UnCompWram {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::MidiKey2Freq => GbaMachineHleSoftwareInterrupt::MidiKey2Freq {
            key_argument_address: register_file.read_register(0).unwrap_or(0),
            pitch: register_file.read_register(1).unwrap_or(0),
            fractional_key: register_file.read_register(2).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::MultiBoot => GbaMachineHleSoftwareInterrupt::MultiBoot,
        GbaFirmwareHleSoftwareInterrupt::ObjAffineSet => GbaMachineHleSoftwareInterrupt::ObjAffineSet {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
            transform_count: register_file.read_register(2).unwrap_or(0),
            destination_stride: register_file.read_register(3).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::RegisterRamReset => GbaMachineHleSoftwareInterrupt::RegisterRamReset {
            reset_flags: register_file.read_register(0).unwrap_or(0) as u8,
        },
        GbaFirmwareHleSoftwareInterrupt::RlUnCompVram => GbaMachineHleSoftwareInterrupt::RlUnCompVram {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::RlUnCompWram => GbaMachineHleSoftwareInterrupt::RlUnCompWram {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::SoundChannelClear => GbaMachineHleSoftwareInterrupt::SoundChannelClear,
        GbaFirmwareHleSoftwareInterrupt::SoundBias => GbaMachineHleSoftwareInterrupt::SoundBias {
            bias_level: register_file.read_register(0).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::SoundDriverGetJumpList => GbaMachineHleSoftwareInterrupt::SoundDriverGetJumpList {
            destination_address: register_file.read_register(0).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::SoundDriverInit => GbaMachineHleSoftwareInterrupt::SoundDriverInit,
        GbaFirmwareHleSoftwareInterrupt::SoundDriverMain => GbaMachineHleSoftwareInterrupt::SoundDriverMain,
        GbaFirmwareHleSoftwareInterrupt::SoundDriverMode => GbaMachineHleSoftwareInterrupt::SoundDriverMode,
        GbaFirmwareHleSoftwareInterrupt::SoundDriverVsync => GbaMachineHleSoftwareInterrupt::SoundDriverVsync,
        GbaFirmwareHleSoftwareInterrupt::SoundDriverVsyncOff => GbaMachineHleSoftwareInterrupt::SoundDriverVsyncOff,
        GbaFirmwareHleSoftwareInterrupt::SoundDriverVsyncOn => GbaMachineHleSoftwareInterrupt::SoundDriverVsyncOn,
        GbaFirmwareHleSoftwareInterrupt::SoftReset => GbaMachineHleSoftwareInterrupt::SoftReset,
        GbaFirmwareHleSoftwareInterrupt::Stop => GbaMachineHleSoftwareInterrupt::Stop,
        GbaFirmwareHleSoftwareInterrupt::MusicPlayerContinue => GbaMachineHleSoftwareInterrupt::MusicPlayerContinue,
        GbaFirmwareHleSoftwareInterrupt::MusicPlayerFadeOut => GbaMachineHleSoftwareInterrupt::MusicPlayerFadeOut,
        GbaFirmwareHleSoftwareInterrupt::MusicPlayerOpen => GbaMachineHleSoftwareInterrupt::MusicPlayerOpen,
        GbaFirmwareHleSoftwareInterrupt::MusicPlayerStart => GbaMachineHleSoftwareInterrupt::MusicPlayerStart,
        GbaFirmwareHleSoftwareInterrupt::MusicPlayerStop => GbaMachineHleSoftwareInterrupt::MusicPlayerStop,
        GbaFirmwareHleSoftwareInterrupt::HardReset => GbaMachineHleSoftwareInterrupt::HardReset,
        GbaFirmwareHleSoftwareInterrupt::Sqrt => GbaMachineHleSoftwareInterrupt::Sqrt {
            input: register_file.read_register(0).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::VBlankIntrWait => GbaMachineHleSoftwareInterrupt::VBlankIntrWait,
    }
}
