macro_rules! generate_prepared_normal_guest_execution_validation_tests {
    (
        $(
            $test_name:ident => {
                runner: $runner:path,
                thread_name: $thread_name:expr,
                session_id: $session_id:expr,
                send_data_values: $send_data_values:expr,
                machine_index: $machine_index:expr
                $(
                    ,
                    extra_args: ($($extra_arg:expr),* $(,)?)
                )?
                $(,)?
            }
        ),+ $(,)?
    ) => {
        $(
            #[test]
            fn $test_name() {
                $runner(
                    $thread_name,
                    $session_id,
                    $send_data_values,
                    $machine_index
                    $(, $($extra_arg),*)?
                );
            }
        )+
    };
}

pub(super) use generate_prepared_normal_guest_execution_validation_tests;
