use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemory;
use emulation_gba_firmware::{GBA_FIRMWARE_BIOS_BYTE_COUNT, GBA_OFFICIAL_BIOS_CHECKSUM};

use super::memory_access_helpers::checked_transfer_address;
use super::{super::GbaMachine, GBA_CPU_SET_R3_CLOBBER_VALUE};
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

impl GbaMachine {
    pub(super) fn apply_arc_tan(
        &mut self,
        input: u32,
    ) -> Result<(), DolrusError> {
        let (result, scratch_r1, scratch_r3, _) = evaluate_arc_tan(bits_to_i32(input));
        self.arm7tdmi_register_file
            .write_register(0, result as i32 as u32)?;
        self.arm7tdmi_register_file
            .write_register(1, scratch_r1 as u32)?;
        self.arm7tdmi_register_file.write_register(3, scratch_r3 as u32)
    }

    pub(super) fn apply_arc_tan2(
        &mut self,
        x: u32,
        y: u32,
    ) -> Result<(), DolrusError> {
        let mut scratch_r1 = bits_to_i32(y);
        let (result, _) = evaluate_arc_tan2(bits_to_i32(x), bits_to_i32(y), &mut scratch_r1);
        self.arm7tdmi_register_file
            .write_register(0, u32::from(result))?;
        self.arm7tdmi_register_file
            .write_register(1, scratch_r1 as u32)?;
        self.arm7tdmi_register_file
            .write_register(3, GBA_CPU_SET_R3_CLOBBER_VALUE)
    }

    pub(super) fn apply_division(
        &mut self,
        numerator: u32,
        denominator: u32,
    ) -> Result<(), DolrusError> {
        let signed_numerator = bits_to_i32(numerator);
        let signed_denominator = bits_to_i32(denominator);

        if signed_denominator == 0 {
            let quotient = if signed_numerator < 0 { -1 } else { 1 };
            self.arm7tdmi_register_file.write_register(0, quotient as u32)?;
            self.arm7tdmi_register_file
                .write_register(1, signed_numerator as u32)?;
            self.arm7tdmi_register_file.write_register(3, 1)?;
            return Ok(());
        }

        if signed_denominator == -1 && signed_numerator == i32::MIN {
            self.arm7tdmi_register_file.write_register(0, i32::MIN as u32)?;
            self.arm7tdmi_register_file.write_register(1, 0)?;
            self.arm7tdmi_register_file.write_register(3, i32::MIN as u32)?;
            return Ok(());
        }

        let quotient = signed_numerator / signed_denominator;
        let remainder = signed_numerator % signed_denominator;
        self.arm7tdmi_register_file.write_register(0, quotient as u32)?;
        self.arm7tdmi_register_file
            .write_register(1, remainder as u32)?;
        self.arm7tdmi_register_file
            .write_register(3, quotient.wrapping_abs() as u32)
    }

    pub(super) fn apply_get_bios_checksum(&mut self) -> Result<(), DolrusError> {
        self.arm7tdmi_register_file
            .write_register(0, GBA_OFFICIAL_BIOS_CHECKSUM)?;
        self.arm7tdmi_register_file.write_register(1, 1)?;
        self.arm7tdmi_register_file
            .write_register(3, GBA_FIRMWARE_BIOS_BYTE_COUNT as u32)
    }

    pub(super) fn apply_midi_key_to_frequency(
        &mut self,
        key_argument_address: u32,
        pitch: u32,
        fractional_key: u32,
    ) -> Result<(), DolrusError> {
        let key_address = checked_transfer_address(key_argument_address, 4, "MidiKey2Freq key read")?;
        let key = self
            .memory_map
            .load(key_address, emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth::Word)?;
        let exponent = (180.0_f32 - pitch as f32 - (fractional_key as f32 / 256.0_f32)) / 12.0_f32;
        let frequency = (key as f32 / exponent.exp2()) as u32;

        self.arm7tdmi_register_file.write_register(0, frequency)
    }

    pub(super) fn apply_sqrt(
        &mut self,
        input: u32,
    ) -> Result<(), DolrusError> {
        self.arm7tdmi_register_file
            .write_register(0, evaluate_sqrt(input).0)
    }
}

pub(crate) fn hle_arithmetic_extra_cycle_count(software_interrupt: GbaMachineHleSoftwareInterrupt) -> Option<u32> {
    match software_interrupt {
        GbaMachineHleSoftwareInterrupt::ArcTan { input } => Some(evaluate_arc_tan(bits_to_i32(input)).3),
        GbaMachineHleSoftwareInterrupt::ArcTan2 { x, y } => {
            let mut scratch_r1 = bits_to_i32(y);
            Some(evaluate_arc_tan2(bits_to_i32(x), bits_to_i32(y), &mut scratch_r1).1)
        }
        GbaMachineHleSoftwareInterrupt::Div { numerator, denominator } | GbaMachineHleSoftwareInterrupt::DivArm { numerator, denominator } => {
            Some(evaluate_division_cycle_count(numerator, denominator))
        }
        GbaMachineHleSoftwareInterrupt::Sqrt { input } => Some(evaluate_sqrt(input).1),
        _ => None,
    }
}

fn bits_to_i32(value: u32) -> i32 {
    i32::from_le_bytes(value.to_le_bytes())
}

fn evaluate_arc_tan(input: i32) -> (i16, i32, i32, u32) {
    let mut cycle_count = 37;
    cycle_count += multiply_wait_cycle_count(input.wrapping_mul(input));
    let scratch_r1 = -(input.wrapping_mul(input) >> 14);
    cycle_count += multiply_wait_cycle_count(0x00A9_i32.wrapping_mul(scratch_r1));
    let mut polynomial = ((0x00A9_i32.wrapping_mul(scratch_r1)) >> 14).wrapping_add(0x0390);
    cycle_count += multiply_wait_cycle_count(polynomial.wrapping_mul(scratch_r1));
    polynomial = (polynomial.wrapping_mul(scratch_r1) >> 14).wrapping_add(0x091C);
    cycle_count += multiply_wait_cycle_count(polynomial.wrapping_mul(scratch_r1));
    polynomial = (polynomial.wrapping_mul(scratch_r1) >> 14).wrapping_add(0x0FB6);
    cycle_count += multiply_wait_cycle_count(polynomial.wrapping_mul(scratch_r1));
    polynomial = (polynomial.wrapping_mul(scratch_r1) >> 14).wrapping_add(0x16AA);
    cycle_count += multiply_wait_cycle_count(polynomial.wrapping_mul(scratch_r1));
    polynomial = (polynomial.wrapping_mul(scratch_r1) >> 14).wrapping_add(0x2081);
    cycle_count += multiply_wait_cycle_count(polynomial.wrapping_mul(scratch_r1));
    polynomial = (polynomial.wrapping_mul(scratch_r1) >> 14).wrapping_add(0x3651);
    cycle_count += multiply_wait_cycle_count(polynomial.wrapping_mul(scratch_r1));
    polynomial = (polynomial.wrapping_mul(scratch_r1) >> 14).wrapping_add(0xA2F9);
    let result = ((input.wrapping_mul(polynomial)) >> 16) as i16;

    (result, scratch_r1, polynomial, cycle_count)
}

fn evaluate_arc_tan2(
    x: i32,
    y: i32,
    scratch_r1: &mut i32,
) -> (u16, u32) {
    if y == 0 {
        return (if x >= 0 { 0 } else { 0x8000 }, 11);
    }

    if x == 0 {
        return (if y >= 0 { 0x4000 } else { 0xC000 }, 11);
    }

    if y >= 0 {
        if x >= 0 {
            if x >= y {
                let (result, next_r1, _, cycle_count) = evaluate_arc_tan((y << 14) / x);
                *scratch_r1 = next_r1;
                return (result as u16, cycle_count);
            }
        } else if x.wrapping_neg() >= y {
            let (result, next_r1, _, cycle_count) = evaluate_arc_tan((y << 14) / x);
            *scratch_r1 = next_r1;
            return ((result as u16).wrapping_add(0x8000), cycle_count);
        }

        let (result, next_r1, _, cycle_count) = evaluate_arc_tan((x << 14) / y);
        *scratch_r1 = next_r1;
        return (0x4000u16.wrapping_sub(result as u16), cycle_count);
    }

    if x <= 0 {
        if x.wrapping_neg() > y.wrapping_neg() {
            let (result, next_r1, _, cycle_count) = evaluate_arc_tan((y << 14) / x);
            *scratch_r1 = next_r1;
            return ((result as u16).wrapping_add(0x8000), cycle_count);
        }
    } else if x >= y.wrapping_neg() {
        let (result, next_r1, _, cycle_count) = evaluate_arc_tan((y << 14) / x);
        *scratch_r1 = next_r1;
        return (result as u16, cycle_count);
    }

    let (result, next_r1, _, cycle_count) = evaluate_arc_tan((x << 14) / y);
    *scratch_r1 = next_r1;
    (0xC000u16.wrapping_sub(result as u16), cycle_count)
}

fn evaluate_division_cycle_count(
    numerator: u32,
    denominator: u32,
) -> u32 {
    let loops = (denominator.leading_zeros() as i32 - numerator.leading_zeros() as i32).max(1) as u32;
    4 + (13 * loops) + 7
}

fn evaluate_sqrt(input: u32) -> (u32, u32) {
    if input == 0 {
        return (0, 53);
    }

    let mut cycle_count = 15;
    let mut upper = input;
    let mut bound = 1u32;
    while bound < upper {
        upper >>= 1;
        bound <<= 1;
        cycle_count += 6;
    }

    loop {
        cycle_count += 6;
        upper = input;
        let mut accum = 0u32;
        let mut lower = bound;
        loop {
            cycle_count += 5;
            let previous_lower = lower;
            if lower <= (upper >> 1) {
                lower <<= 1;
            }
            if previous_lower >= (upper >> 1) {
                break;
            }
        }
        loop {
            cycle_count += 8;
            accum <<= 1;
            if upper >= lower {
                accum = accum.wrapping_add(1);
                upper = upper.wrapping_sub(lower);
            }
            if lower == bound {
                break;
            }
            lower >>= 1;
        }
        let previous_bound = bound;
        bound = bound.wrapping_add(accum) >> 1;
        if bound >= previous_bound {
            return (previous_bound, cycle_count);
        }
    }
}

fn multiply_wait_cycle_count(value: i32) -> u32 {
    let bits = value as u32;

    if bits & 0xFFFF_FF00 == 0xFFFF_FF00 || bits & 0xFFFF_FF00 == 0 {
        1
    } else if bits & 0xFFFF_0000 == 0xFFFF_0000 || bits & 0xFFFF_0000 == 0 {
        2
    } else if bits & 0xFF00_0000 == 0xFF00_0000 || bits & 0xFF00_0000 == 0 {
        3
    } else {
        4
    }
}
