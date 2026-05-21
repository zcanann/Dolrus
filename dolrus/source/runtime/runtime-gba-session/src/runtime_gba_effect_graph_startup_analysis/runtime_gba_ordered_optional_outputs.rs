pub(in crate::runtime_gba_effect_graph_startup_analysis) fn ordered_present_outputs_from_optional_outputs<T>(optional_outputs: Vec<Option<T>>) -> Vec<T> {
    let mut present_outputs = Vec::new();
    for optional_output in optional_outputs {
        if let Some(output) = optional_output {
            present_outputs.push(output);
        }
    }
    present_outputs
}

#[cfg(test)]
mod tests {
    use super::ordered_present_outputs_from_optional_outputs;

    #[test]
    fn ordered_present_outputs_preserves_survivor_order() {
        let outputs = ordered_present_outputs_from_optional_outputs(vec![Some(1), None, Some(3), Some(5), None]);

        assert_eq!(outputs, vec![1, 3, 5]);
    }
}
