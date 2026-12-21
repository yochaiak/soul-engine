use soul_runtime::polynomial::{
    ProjectiveError, ProjectiveLearner, ProjectiveProgram, ProjectiveSegment, ProjectiveSegmentPlan,
};

type Pair = (i128, i128);

fn evaluate(
    program: &ProjectiveProgram,
    points: &[Pair],
) -> (bool, Vec<Result<Pair, ProjectiveError>>) {
    if let Ok(segment) = ProjectiveSegment::from_points(points) {
        if let Ok(plan) = ProjectiveSegmentPlan::compile(program, segment) {
            return (true, plan.values().collect());
        }
    }
    let values = points
        .iter()
        .map(|&(numerator, denominator)| program.evaluate_rational(numerator, denominator))
        .collect();
    (false, values)
}

fn main() {
    let mut learner = ProjectiveLearner::default();
    for x in [2, 3, 4, 5] {
        learner.push((x, 1), (1, x)).expect("current observation");
    }
    let reciprocal = learner.infer().expect("reciprocal");
    let program = ProjectiveProgram::from_law(reciprocal)
        .followed_by(reciprocal)
        .expect("two-step program");

    let grid = [(-2, 1), (-1, 1), (0, 1), (1, 1), (2, 1)];
    let (certified, results) = evaluate(&program, &grid);
    assert!(certified);
    assert_eq!(results[2], Err(ProjectiveError::Pole));
    println!("Certified grid {results:?}");

    // Keep both endpoints but change a current interior point.
    let changed = [(-2, 1), (-1, 1), (9, 1), (1, 1), (2, 1)];
    let (certified, results) = evaluate(&program, &changed);
    assert!(!certified);
    assert_eq!(results[2], Ok((9, 1)));
    println!("Literal changed inputs {results:?}");
}
