pub(in crate::runtime_gba_effect_graph_startup_analysis) fn ordered_survivor_outputs_from_optional_outputs<T>(optional_outputs: Box<[Option<T>]>) -> Box<[T]> {
    let mut survivor_outputs = Vec::with_capacity(optional_outputs.len());
    for optional_output in optional_outputs {
        if let Some(output) = optional_output {
            survivor_outputs.push(output);
        }
    }
    survivor_outputs.into_boxed_slice()
}

#[cfg(test)]
mod tests {
    use super::ordered_survivor_outputs_from_optional_outputs;

    #[test]
    fn ordered_survivor_outputs_preserves_survivor_order() {
        let outputs = ordered_survivor_outputs_from_optional_outputs(Box::new([Some(1), None, Some(3), Some(5), None]));

        assert_eq!(outputs.as_ref(), &[1, 3, 5]);
    }
}
