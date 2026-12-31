#[derive(Default, Debug, PartialEq)]
pub struct Score {
    pub matched: usize,
    pub mismatch: usize,
    pub undecided: usize,
}
impl Score {
    pub fn add(&mut self, expected: &str, actual: &str) {
        if !matches!(expected, "male" | "female") {
            return;
        }
        if !matches!(actual, "male" | "female") {
            self.undecided += 1;
        } else if actual == expected {
            self.matched += 1;
        } else {
            self.mismatch += 1;
        }
    }
    pub fn percent(&self) -> String {
        let n = self.matched + self.mismatch;
        if n == 0 {
            "—".into()
        } else {
            format!("{:.1}%", 100. * self.matched as f64 / n as f64)
        }
    }
}
#[test]
fn separate_coverage_from_agreement() {
    let mut score = Score::default();
    score.add("", "female");
    score.add("male", "child");
    score.add("female", "review");
    assert_eq!(score.percent(), "—");
    score.add("female", "female");
    score.add("male", "female");
    assert_eq!(score.percent(), "50.0%");
    assert_eq!(score.undecided, 2);
}
