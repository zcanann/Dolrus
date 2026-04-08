mod guest_started_later_completion_test_common;
mod guest_started_normal_32_later_completion_test_support;
mod guest_started_normal_8_later_completion_test_support;

macro_rules! generate_guest_started_normal_later_completion_tests {
    (
        $(
            $test_name:ident => {
                runner: $runner:path,
                thread_name: $thread_name:expr,
                session_id: $session_id:expr,
                send_data_values: $send_data_values:expr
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
                    $send_data_values
                    $(, $($extra_arg),*)?
                );
            }
        )+
    };
}

pub(super) use generate_guest_started_normal_later_completion_tests;
pub(super) use guest_started_normal_8_later_completion_test_support::*;
pub(super) use guest_started_normal_32_later_completion_test_support::*;
