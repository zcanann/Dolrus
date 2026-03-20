use super::super::super::super::GbaMachine;
use super::super::prefetch_scenarios::RegisterExpectation;

pub(in super::super::super) fn assert_register_expectation(
    machine: &GbaMachine,
    register_expectation: RegisterExpectation,
) {
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(register_expectation.register_index)
            .unwrap(),
        register_expectation.value
    );
}

pub(in super::super::super) fn assert_register_expectations(
    machine: &GbaMachine,
    register_expectations: &[RegisterExpectation],
) {
    for register_expectation in register_expectations {
        assert_register_expectation(machine, *register_expectation);
    }
}
