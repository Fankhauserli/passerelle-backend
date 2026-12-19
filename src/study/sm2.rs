use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(i16)]
pub enum Sm2Rating {
    Again = 1,
    Hard = 3,
    Good = 4,
    Easy = 5,
}

impl Sm2Rating {
    pub fn from_i16(val: i16) -> Option<Self> {
        match val {
            1 => Some(Self::Again),
            3 => Some(Self::Hard),
            4 => Some(Self::Good),
            5 => Some(Self::Easy),
            _ => None,
        }
    }

    pub fn quality(self) -> f64 {
        self as i16 as f64
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sm2State {
    pub repetitions: i32,
    pub interval_days: i32,
    pub ease_factor: f64,
    pub lapses: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sm2Outcome {
    pub state: Sm2State,
    pub due_at: DateTime<Utc>,
}

pub fn review_sm2(prev: Sm2State, rating: Sm2Rating, now: DateTime<Utc>) -> Sm2Outcome {
    let min_ef = 1.30_f64;

    let next_state = match rating {
        Sm2Rating::Again => Sm2State {
            repetitions: 0,
            interval_days: 1,
            ease_factor: ((prev.ease_factor - 0.20).max(min_ef) * 100.0).round() / 100.0,
            lapses: prev.lapses + 1,
        },
        _ => {
            let q = rating.quality();
            let raw_ef = prev.ease_factor + (0.1 - (5.0 - q) * (0.08 + (5.0 - q) * 0.02));
            let ease_factor = (raw_ef.max(min_ef) * 100.0).round() / 100.0;

            let interval_days = match prev.repetitions {
                0 => {
                    if rating == Sm2Rating::Easy {
                        4
                    } else {
                        1
                    }
                }
                1 => {
                    if rating == Sm2Rating::Easy {
                        8
                    } else {
                        6
                    }
                }
                _ => {
                    let base = (prev.interval_days as f64) * ease_factor;
                    let scaled = match rating {
                        Sm2Rating::Hard => base * 0.8,
                        Sm2Rating::Easy => base * 1.3,
                        _ => base,
                    };
                    (scaled.round() as i32).max(prev.interval_days + 1)
                }
            };

            Sm2State {
                repetitions: prev.repetitions + 1,
                interval_days,
                ease_factor,
                lapses: prev.lapses,
            }
        }
    };

    Sm2Outcome {
        state: next_state,
        due_at: now + Duration::days(next_state.interval_days as i64),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn good_ratings_progress_1_6_then_ef_scaled() {
        let now = Utc::now();
        let initial = Sm2State {
            repetitions: 0,
            interval_days: 0,
            ease_factor: 2.50,
            lapses: 0,
        };

        let r1 = review_sm2(initial, Sm2Rating::Good, now);
        assert_eq!(r1.state.repetitions, 1);
        assert_eq!(r1.state.interval_days, 1);
        assert_eq!(r1.state.ease_factor, 2.50);
        assert_eq!(r1.state.lapses, 0);

        let r2 = review_sm2(r1.state, Sm2Rating::Good, now);
        assert_eq!(r2.state.repetitions, 2);
        assert_eq!(r2.state.interval_days, 6);

        let r3 = review_sm2(r2.state, Sm2Rating::Good, now);
        assert_eq!(r3.state.repetitions, 3);
        assert_eq!(r3.state.interval_days, 15);
        assert_eq!(r3.due_at, now + Duration::days(15));
    }

    #[test]
    fn again_resets_reps_increments_lapses_and_floors_ease_factor() {
        let now = Utc::now();
        let state = Sm2State {
            repetitions: 4,
            interval_days: 20,
            ease_factor: 1.40,
            lapses: 1,
        };

        let r = review_sm2(state, Sm2Rating::Again, now);
        assert_eq!(r.state.repetitions, 0);
        assert_eq!(r.state.interval_days, 1);
        assert_eq!(r.state.lapses, 2);
        assert_eq!(r.state.ease_factor, 1.30);
    }

    #[test]
    fn easy_gives_longer_initial_and_second_intervals() {
        let now = Utc::now();
        let initial = Sm2State {
            repetitions: 0,
            interval_days: 0,
            ease_factor: 2.50,
            lapses: 0,
        };

        let r1 = review_sm2(initial, Sm2Rating::Easy, now);
        assert_eq!(r1.state.interval_days, 4);
        assert_eq!(r1.state.ease_factor, 2.60);

        let r2 = review_sm2(r1.state, Sm2Rating::Easy, now);
        assert_eq!(r2.state.interval_days, 8);
    }
}
