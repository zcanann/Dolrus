use emulation_arm_core::ArmExecutionMode;

pub(super) const GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION: u32 = 0;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct GbaMachineArm7tdmiExecutableEffectBlockKey {
    execution_mode_key: u8,
    instruction_address: u32,
    executable_region_generation: u32,
}

impl GbaMachineArm7tdmiExecutableEffectBlockKey {
    pub(super) const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        executable_region_generation: u32,
    ) -> Self {
        Self {
            execution_mode_key: execution_mode_key(execution_mode),
            instruction_address,
            executable_region_generation,
        }
    }

    pub(super) const fn for_static_region(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Self {
        Self::new(instruction_address, execution_mode, GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION)
    }
}

const fn execution_mode_key(execution_mode: ArmExecutionMode) -> u8 {
    match execution_mode {
        ArmExecutionMode::Arm => 0,
        ArmExecutionMode::Thumb => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executable_effect_block_key_orders_by_mode_address_and_generation() {
        let older_thumb_key = GbaMachineArm7tdmiExecutableEffectBlockKey::new(0x0200_0000, ArmExecutionMode::Thumb, 1);
        let newer_thumb_key = GbaMachineArm7tdmiExecutableEffectBlockKey::new(0x0200_0000, ArmExecutionMode::Thumb, 2);
        let later_thumb_key = GbaMachineArm7tdmiExecutableEffectBlockKey::new(0x0200_0002, ArmExecutionMode::Thumb, 1);
        let arm_key = GbaMachineArm7tdmiExecutableEffectBlockKey::new(0x0200_0000, ArmExecutionMode::Arm, 1);

        assert!(arm_key < older_thumb_key);
        assert!(older_thumb_key < later_thumb_key);
        assert!(older_thumb_key < newer_thumb_key);
    }
}
