//! Points for one solve.

/// Challenge points minus the penalty for each revealed hint, never below zero.
pub fn earned(points: i32, hint_penalty: i32, hints_revealed: i64) -> i32 {
    let earned = i64::from(points) - i64::from(hint_penalty).saturating_mul(hints_revealed);
    earned.clamp(0, i64::from(i32::MAX)) as i32
}

/// Share of failed attempts, used as the measured difficulty (0 to 1).
pub fn difficulty(attempts: i64, solves: i64) -> f64 {
    if attempts == 0 { 0.2 } else { ((attempts - solves) as f64 / attempts as f64).clamp(0.0, 1.0) }
}

/// Difficulty is measured again after this many new attempts.
pub const DIFFICULTY_REFRESH_EVERY: i64 = 10;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hints_cost_points_but_never_go_negative() {
        assert_eq!(earned(100, 10, 2), 80);
        assert_eq!(earned(100, 60, 2), 0);
        assert_eq!(earned(100, i32::MAX, i64::MAX), 0);
        assert_eq!(difficulty(10, 3), 0.7);
    }
}
