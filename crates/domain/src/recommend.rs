//! Which unsolved challenges to suggest next.
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

const CO_SOLVE_WEIGHT: f64 = 0.6;
const PATH_BOOST: f64 = 0.3;

#[derive(Debug, Clone)]
pub struct Candidate {
    pub id: Uuid,
    pub points: i32,
    pub difficulty_score: f64,
    pub skills: Vec<Uuid>,
}

/// Signals from other students and from learning paths. Empty for the rule-based ranking.
#[derive(Debug, Default)]
pub struct Signals {
    /// For each candidate: students who solved it and also something this student solved.
    pub co_solves: HashMap<Uuid, i64>,
    /// Learning paths as challenge to step order.
    pub paths: Vec<HashMap<Uuid, i32>>,
    pub solved: HashSet<Uuid>,
}

/// Mean competency in the challenge's skills, minus a penalty for a difficulty that does not fit.
fn rule(candidate: &Candidate, competency: &HashMap<Uuid, f64>, average: f64) -> f64 {
    let matched = if candidate.skills.is_empty() {
        0.0
    } else {
        let sum: f64 = candidate.skills.iter().map(|s| competency.get(s).copied().unwrap_or(0.0)).sum();
        sum / candidate.skills.len() as f64
    };
    matched - (average - candidate.difficulty_score * 100.0).abs() * 0.3
}

fn follows_a_solved_step(id: Uuid, signals: &Signals) -> bool {
    signals.paths.iter().any(|path| {
        path.get(&id).is_some_and(|order| signals.solved.iter().any(|s| path.get(s).is_some_and(|o| o < order)))
    })
}

/// Returns indexes into `candidates` with their scores, best first. `signals` selects the graph ranking.
pub fn rank(
    candidates: &[Candidate],
    competency: &HashMap<Uuid, f64>,
    signals: Option<&Signals>,
    limit: usize,
) -> Vec<(usize, f64)> {
    let average =
        if competency.is_empty() { None } else { Some(competency.values().sum::<f64>() / competency.len() as f64) };
    let mut scored: Vec<(usize, f64)>;
    match (signals, average) {
        (None, None) => {
            // Nothing is known about the student yet: start with the cheapest challenges.
            scored = candidates.iter().enumerate().map(|(i, _)| (i, 0.0)).collect();
            scored.sort_by_key(|(i, _)| candidates[*i].points);
        }
        _ => {
            let most = signals.and_then(|s| s.co_solves.values().max()).copied().unwrap_or(0);
            scored = candidates
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let mut score = average.map_or(0.0, |average| rule(c, competency, average));
                    if let Some(signals) = signals {
                        if most > 0 {
                            let shared = signals.co_solves.get(&c.id).copied().unwrap_or(0);
                            score += shared as f64 / most as f64 * CO_SOLVE_WEIGHT;
                        }
                        if follows_a_solved_step(c.id, signals) {
                            score += PATH_BOOST;
                        }
                    }
                    (i, score)
                })
                .collect();
            scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        }
    }
    scored.truncate(limit);
    scored
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(n: u128, points: i32, difficulty_score: f64, skills: &[u128]) -> Candidate {
        Candidate {
            id: Uuid::from_u128(n),
            points,
            difficulty_score,
            skills: skills.iter().map(|s| Uuid::from_u128(*s)).collect(),
        }
    }

    #[test]
    fn newcomers_get_the_cheapest_challenges() {
        let pool = [candidate(1, 300, 0.2, &[]), candidate(2, 100, 0.2, &[]), candidate(3, 200, 0.2, &[])];
        let order: Vec<_> = rank(&pool, &HashMap::new(), None, 2).iter().map(|(i, _)| *i).collect();
        assert_eq!(order, [1, 2]);
    }

    #[test]
    fn matching_skills_rank_first() {
        let pool = [candidate(1, 100, 0.5, &[]), candidate(2, 100, 0.5, &[9])];
        let ranked = rank(&pool, &HashMap::from([(Uuid::from_u128(9), 50.0)]), None, 10);
        assert_eq!(ranked, [(1, 50.0), (0, 0.0)]);
    }

    #[test]
    fn graph_signals_change_the_order() {
        let pool = [candidate(1, 100, 0.2, &[]), candidate(2, 100, 0.2, &[]), candidate(3, 100, 0.2, &[])];
        let (one, two, three, done) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3), Uuid::from_u128(7));
        let signals = Signals {
            co_solves: HashMap::from([(two, 4), (three, 2)]),
            paths: vec![HashMap::from([(done, 1), (three, 2)]), HashMap::from([(one, 1), (done, 2)])],
            solved: HashSet::from([done]),
        };
        let order: Vec<_> = rank(&pool, &HashMap::new(), Some(&signals), 3);
        assert_eq!(order.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [1, 2, 0]);
        assert!((order[1].1 - 0.6).abs() < 1e-9);
    }
}
