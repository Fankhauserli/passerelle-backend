use serde::{Deserialize, Serialize};

/// Round to the nearest half-point (0.5), clamped to Swiss grade scale [1.0, 6.0].
pub fn round_to_half(grade: f64) -> f64 {
    let clamped = grade.clamp(1.0, 6.0);
    (clamped * 2.0).round() / 2.0
}

/// Official SBFI/SMK linear grade formula: `1 + 5 * (earned / max)`, rounded to 0.5.
pub fn swiss_grade_from_points(earned: f64, max_points: f64) -> Option<f64> {
    if !earned.is_finite() || !max_points.is_finite() || max_points <= 0.0 || earned < 0.0 {
        return None;
    }
    let ratio = (earned / max_points).clamp(0.0, 1.0);
    Some(round_to_half(1.0 + 5.0 * ratio))
}

/// Combine written and oral grades equally (50/50), rounded to 0.5.
pub fn combine_written_oral(written: f64, oral: f64) -> f64 {
    round_to_half((written + oral) / 2.0)
}

/// Combine Naturwissenschaften sub-grades (Biologie, Chemie, Physik; 1/3 each), rounded to 0.5.
pub fn combine_naturwissenschaften(bio: f64, chem: f64, phys: f64) -> f64 {
    round_to_half((bio + chem + phys) / 3.0)
}

/// Combine Geistes- & Sozialwissenschaften sub-grades (Geschichte, Geografie; 1/2 each), rounded to 0.5.
pub fn combine_geistes_sozial(gs: f64, gg: f64) -> f64 {
    round_to_half((gs + gg) / 2.0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BestehensnormArea {
    pub area: String,
    pub label: String,
    pub grade: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BestehensnormResult {
    pub areas: Vec<BestehensnormArea>,
    pub sum: f64,
    pub below_4_count: usize,
    pub min_grade: f64,
    pub passed: bool,
}

/// Evaluate official SBFI/SMK Bestehensnorm:
/// 1. Sum of the 5 area grades >= 20.0
/// 2. At most 2 grades < 4.0
/// 3. No grade < 2.0
pub fn evaluate_bestehensnorm(areas: Vec<BestehensnormArea>) -> BestehensnormResult {
    let sum: f64 = (areas.iter().map(|a| a.grade).sum::<f64>() * 10.0).round() / 10.0;
    let below_4_count = areas.iter().filter(|a| a.grade < 4.0).count();
    let min_grade = areas.iter().map(|a| a.grade).fold(f64::INFINITY, f64::min);
    let min_grade = if min_grade.is_finite() {
        min_grade
    } else {
        0.0
    };
    let passed = areas.len() == 5 && sum >= 20.0 && below_4_count <= 2 && min_grade >= 2.0;

    BestehensnormResult {
        areas,
        sum,
        below_4_count,
        min_grade,
        passed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swiss_grade_formula_and_rounding() {
        assert_eq!(swiss_grade_from_points(0.0, 60.0), Some(1.0));
        assert_eq!(swiss_grade_from_points(60.0, 60.0), Some(6.0));
        assert_eq!(swiss_grade_from_points(36.0, 60.0), Some(4.0));
        // 45/60 => 1 + 3.75 = 4.75 => rounds to 5.0
        assert_eq!(swiss_grade_from_points(45.0, 60.0), Some(5.0));
        // 30/60 => 3.5
        assert_eq!(swiss_grade_from_points(30.0, 60.0), Some(3.5));
        // invalid inputs
        assert_eq!(swiss_grade_from_points(10.0, 0.0), None);
        assert_eq!(swiss_grade_from_points(-1.0, 60.0), None);
    }

    #[test]
    fn weighted_exam_combiners() {
        assert_eq!(combine_written_oral(4.5, 5.0), 5.0);
        assert_eq!(combine_naturwissenschaften(4.0, 4.5, 5.0), 4.5);
        assert_eq!(combine_geistes_sozial(4.0, 5.0), 4.5);
    }

    fn make_areas(grades: [f64; 5]) -> Vec<BestehensnormArea> {
        let names = [
            "mathematik",
            "naturwissenschaften",
            "geistes_sozial",
            "deutsch",
            "englisch",
        ];
        names
            .iter()
            .zip(grades.iter())
            .map(|(n, g)| BestehensnormArea {
                area: (*n).into(),
                label: (*n).into(),
                grade: *g,
            })
            .collect()
    }

    #[test]
    fn bestehensnorm_exact_rules() {
        // Exact pass with 2 below 4.0 and min 2.0: 2.0 + 3.5 + 4.5 + 5.0 + 5.0 = 20.0
        assert!(evaluate_bestehensnorm(make_areas([2.0, 3.5, 4.5, 5.0, 5.0])).passed);
        // Fail: grade < 2.0 even with sum >= 20
        assert!(!evaluate_bestehensnorm(make_areas([1.5, 5.0, 5.0, 5.0, 5.0])).passed);
        // Fail: 3 grades < 4.0 even with sum >= 20 (impossible? 3.5+3.5+3.5+6+6=22.5)
        assert!(!evaluate_bestehensnorm(make_areas([3.5, 3.5, 3.5, 6.0, 6.0])).passed);
        // Fail: sum < 20.0
        assert!(!evaluate_bestehensnorm(make_areas([3.5, 4.0, 4.0, 4.0, 4.0])).passed);
    }
}
