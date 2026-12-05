pub mod overview_graph;
pub mod pitch_graph;
pub mod vowel_space;

/// Horizontal position of history index `i` when the newest sample is pinned to the right edge
/// and the plot always spans `capacity` samples (so the graph scrolls instead of stretching).
pub fn x_of(i: usize, len: usize, capacity: usize, width: f32) -> f32 {
    let from_right = (len - 1 - i) as f32;
    width - from_right * width / (capacity.max(2) - 1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_is_at_the_right_edge_and_spacing_is_fixed() {
        assert_eq!(x_of(9, 10, 101, 100.0), 100.0);
        assert!((x_of(8, 10, 101, 100.0) - 99.0).abs() < 1e-4);
        assert!((x_of(0, 101, 101, 100.0)).abs() < 1e-4);
    }
}
