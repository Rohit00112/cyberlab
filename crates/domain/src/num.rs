//! Rounding that matches the values already stored and shown by the platform.

/// Rounds to `digits` decimals, ties to even on the exact binary value (as Python's `round`).
pub fn round_to(value: f64, digits: usize) -> f64 {
    format!("{value:.digits$}").parse().unwrap_or(value)
}

/// Rounds to a whole number, ties to even.
pub fn round(value: f64) -> i64 {
    value.round_ties_even() as i64
}

/// `part / whole` rounded, or 0 when there is nothing to divide by.
pub fn ratio(part: i64, whole: i64, digits: usize) -> f64 {
    if whole == 0 { 0.0 } else { round_to(part as f64 / whole as f64, digits) }
}

pub fn median(values: &mut [f64]) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    match values.len() {
        0 => None,
        n if n % 2 == 1 => Some(values[middle]),
        _ => Some((values[middle - 1] + values[middle]) / 2.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_matches_the_previous_service() {
        assert_eq!((round(0.5), round(1.5), round(2.5)), (0, 2, 2));
        assert_eq!(round_to(2.675, 2), 2.67);
        assert_eq!(round_to(0.125, 2), 0.12);
        assert_eq!(ratio(2, 3, 4), 0.6667);
        assert_eq!(ratio(1, 0, 4), 0.0);
        assert_eq!(median(&mut [3.0, 1.0, 2.0, 10.0]), Some(2.5));
        assert_eq!(median(&mut []), None);
    }
}
