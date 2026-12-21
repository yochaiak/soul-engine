//! An exact certificate for one finite affine segment of raw input pairs.
use super::{coordinate, gcd, ProjectiveError, ProjectiveProgram, MAX_PROJECTIVE_PROGRAM_STEPS};

type Pair = (i128, i128);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectiveSegmentError {
    Empty,
    NonPositiveDenominator,
    NonAffine,
    EndpointOverflow,
    /// The bounded endpoint proof cannot certify this segment. The ordinary
    /// checked evaluator still determines each point's value or refusal.
    Unproved,
}

/// A nonempty affine segment of raw integer pairs with positive denominators.
/// The input pairs need not be reduced. They are supplied or verified by the
/// caller for the current request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectiveSegment {
    first: Pair,
    last: Pair,
    count: usize,
}

impl ProjectiveSegment {
    pub fn from_endpoints(
        first: Pair,
        last: Pair,
        count: usize,
    ) -> Result<Self, ProjectiveSegmentError> {
        let span = count.checked_sub(1).ok_or(ProjectiveSegmentError::Empty)?;
        if first.1 <= 0 || last.1 <= 0 {
            return Err(ProjectiveSegmentError::NonPositiveDenominator);
        }
        let affine = if span == 0 {
            first == last
        } else {
            first.0.abs_diff(last.0) % span as u128 == 0
                && first.1.abs_diff(last.1) % span as u128 == 0
        };
        if !affine {
            return Err(ProjectiveSegmentError::NonAffine);
        }
        Ok(Self { first, last, count })
    }

    pub fn from_step(
        first: Pair,
        step: Pair,
        count: usize,
    ) -> Result<Self, ProjectiveSegmentError> {
        let span = count.checked_sub(1).ok_or(ProjectiveSegmentError::Empty)? as u128;
        if first.1 <= 0 {
            return Err(ProjectiveSegmentError::NonPositiveDenominator);
        }
        let endpoint = |value, stride: i128| {
            stride.unsigned_abs().checked_mul(span)
                .and_then(|distance| advance(value, stride < 0, distance))
                .ok_or(ProjectiveSegmentError::EndpointOverflow)
        };
        let last = (endpoint(first.0, step.0)?, endpoint(first.1, step.1)?);
        Self::from_endpoints(first, last, count)
    }

    /// Infer the raw step from the first two points and verify every
    /// remaining supplied point. This scans the whole slice.
    pub fn from_points(points: &[Pair]) -> Result<Self, ProjectiveSegmentError> {
        let Some(&first) = points.first() else {
            return Err(ProjectiveSegmentError::Empty);
        };
        let count = points.len();
        let last = points[count - 1];
        if count <= 2 {
            return Self::from_endpoints(first, last, count);
        }

        // On at least three regularly spaced points, a step fitting the
        // endpoints must itself fit i128, even if their full difference won't.
        let second = points[1];
        let step = (
            second.0.checked_sub(first.0).ok_or(ProjectiveSegmentError::NonAffine)?,
            second.1.checked_sub(first.1).ok_or(ProjectiveSegmentError::NonAffine)?,
        );
        let segment = Self::from_step(first, step, count)?;
        if segment.last != last {
            return Err(ProjectiveSegmentError::NonAffine);
        }
        let mut preceding = second;
        for &point in &points[2..] {
            if preceding.0.checked_add(step.0) != Some(point.0)
                || preceding.1.checked_add(step.1) != Some(point.1)
            {
                return Err(ProjectiveSegmentError::NonAffine);
            }
            preceding = point;
        }
        Ok(segment)
    }

    pub const fn point_count(&self) -> usize {
        self.count
    }

    pub fn point(&self, index: usize) -> Option<Pair> {
        if index >= self.count {
            return None;
        }
        Some(point_at(self.first, self.last, self.count - 1, index))
    }
}

// Sign-bit bias preserves signed order on the unsigned axis. A displacement
// spanning the entire signed width can be advanced without a signed product.
fn advance(value: i128, backwards: bool, displacement: u128) -> Option<i128> {
    const SIGN: u128 = 1 << 127;
    let biased = (value as u128) ^ SIGN;
    let next = if backwards {
        biased.checked_sub(displacement)?
    } else {
        biased.checked_add(displacement)?
    };
    Some((next ^ SIGN) as i128)
}

fn point_at(first: Pair, last: Pair, span: usize, index: usize) -> Pair {
    if span == 0 {
        return first;
    }
    let ordinate = |start: i128, end: i128| {
        let step = start.abs_diff(end) / span as u128;
        // index <= span, so the offset stays within the two signed endpoints.
        advance(start, end < start, step * index as u128)
            .expect("affine segment stays within its endpoints")
    };
    (ordinate(first.0, last.0), ordinate(first.1, last.1))
}

fn symmetric(value: Option<i128>) -> Result<i128, ProjectiveSegmentError> {
    value.filter(|&value| value != i128::MIN).ok_or(ProjectiveSegmentError::Unproved)
}

fn signed_row(a: i128, b: i128, (n, d): Pair) -> Result<i128, ProjectiveSegmentError> {
    let left = symmetric(a.checked_mul(n))?;
    let right = symmetric(b.checked_mul(d))?;
    symmetric(left.checked_add(right))
}

fn signed_image([a, b, c, d]: [i128; 4], input: Pair) -> Result<Pair, ProjectiveSegmentError> {
    Ok((signed_row(a, b, input)?, signed_row(c, d, input)?))
}

// Call only when the endpoint denominators are not both zero. Both magnitudes
// are <= i128::MAX, so a signed-width-spanning sum fits unsigned arithmetic.
fn zero_index(first: i128, last: i128, span: usize) -> Option<usize> {
    if first == 0 {
        return Some(0);
    }
    if last == 0 {
        return Some(span);
    }
    if (first < 0) == (last < 0) {
        return None;
    }
    let (left, right) = (first.unsigned_abs(), last.unsigned_abs());
    let divisor = gcd(left, right);
    let denominator = (left + right) / divisor;
    let span = span as u128;
    // The numerator and denominator are coprime. Divide before multiplying
    // so the intermediate result never exceeds the last index.
    if span % denominator == 0 {
        Some(((span / denominator) * (left / divisor)) as usize)
    } else {
        None
    }
}

/// A sufficient signed endpoint proof for the checked program on exactly
/// one current raw input segment. Failed compilation grants no conclusion
/// about any point. Fall back to the literal checked program for its outcomes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectiveSegmentPlan {
    input: ProjectiveSegment,
    first: Pair,
    last: Pair,
    step: Pair,
    poles: [usize; MAX_PROJECTIVE_PROGRAM_STEPS],
    pole_count: usize,
    all_poles: bool,
}

impl ProjectiveSegmentPlan {
    pub fn compile(
        program: &ProjectiveProgram,
        input: ProjectiveSegment,
    ) -> Result<Self, ProjectiveSegmentError> {
        let mut first = input.first;
        let mut last = input.last;
        let span = input.count - 1;
        let mut poles = [0; MAX_PROJECTIVE_PROGRAM_STEPS];
        let mut pole_count = 0;
        let mut all_poles = false;

        for law in program.steps() {
            // Each raw prefix component is affine in the index. At a finite
            // prefix, the canonical pair divides both by a common gcd and
            // takes a common sign. Checking each raw endpoint product AND
            // sum in the symmetric signed range therefore bounds both the
            // normalization and the next literal checked operation everywhere.
            first = signed_image(law.coefficients(), first)?;
            last = signed_image(law.coefficients(), last)?;
            if first.1 == 0 && last.1 == 0 {
                // Every still-defined input now stops at or before this pole.
                all_poles = true;
                pole_count = 0;
                break;
            }
            if let Some(index) = zero_index(first.1, last.1, span) {
                if !poles[..pole_count].contains(&index) {
                    poles[pole_count] = index;
                    pole_count += 1;
                }
            }
        }

        // For a one- or two-point segment, use the endpoints directly. A
        // two-point slope can exceed i128 even though both endpoints fit.
        let step = if span >= 2 && !all_poles {
            let slope = |a: i128, b: i128| {
                // Its magnitude is at most 2 * i128::MAX / span.
                let magnitude = (a.abs_diff(b) / span as u128) as i128;
                if b < a { -magnitude } else { magnitude }
            };
            (slope(first.0, last.0), slope(first.1, last.1))
        } else {
            (0, 0)
        };
        poles[..pole_count].sort_unstable();
        Ok(Self { input, first, last, step, poles, pole_count, all_poles })
    }

    pub const fn input(&self) -> ProjectiveSegment {
        self.input
    }

    pub const fn all_poles(&self) -> bool {
        self.all_poles
    }

    /// Sorted isolated prefix pole indices. Empty for a wholly undefined
    /// segment, which is reported separately by `all_poles()`.
    pub fn pole_indices(&self) -> &[usize] {
        &self.poles[..self.pole_count]
    }

    pub fn value_at(&self, index: usize) -> Option<Result<Pair, ProjectiveError>> {
        if index >= self.input.count {
            return None;
        }
        if self.all_poles || self.pole_indices().binary_search(&index).is_ok() {
            return Some(Err(ProjectiveError::Pole));
        }
        let raw = point_at(self.first, self.last, self.input.count - 1, index);
        Some(normalized(raw))
    }

    /// Evaluate the whole certified segment in order with one recurrence
    /// step per point. Only defined final outputs are rationally normalized.
    pub fn values(&self) -> ProjectiveSegmentValues<'_> {
        ProjectiveSegmentValues { plan: self, raw: self.first, index: 0, next_pole: 0 }
    }
}

fn normalized(raw: Pair) -> Result<Pair, ProjectiveError> {
    coordinate(raw).map(|value| (value.n, value.d))
}

pub struct ProjectiveSegmentValues<'a> {
    plan: &'a ProjectiveSegmentPlan,
    raw: Pair,
    index: usize,
    next_pole: usize,
}

impl Iterator for ProjectiveSegmentValues<'_> {
    type Item = Result<Pair, ProjectiveError>;

    fn next(&mut self) -> Option<Self::Item> {
        let count = self.plan.input.count;
        if self.index == count {
            return None;
        }
        let index = self.index;
        self.index += 1;
        if self.plan.all_poles {
            return Some(Err(ProjectiveError::Pole));
        }
        let raw = self.raw;
        if self.index == count - 1 {
            self.raw = self.plan.last;
        } else if self.index < count {
            // Exact additions stay within the certified signed endpoints.
            self.raw.0 += self.plan.step.0;
            self.raw.1 += self.plan.step.1;
        }

        if self.plan.pole_indices().get(self.next_pole) == Some(&index) {
            self.next_pole += 1;
            Some(Err(ProjectiveError::Pole))
        } else {
            Some(normalized(raw))
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.plan.input.count - self.index;
        (remaining, Some(remaining))
    }
}

impl ExactSizeIterator for ProjectiveSegmentValues<'_> {}
impl core::iter::FusedIterator for ProjectiveSegmentValues<'_> {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::polynomial::{ProjectiveDirectionalPlan, ProjectiveLaw, ProjectiveLearner};

    fn acquired([a, b, c, d]: [i128; 4], observations: [i128; 4]) -> ProjectiveLaw {
        let mut learner = ProjectiveLearner::default();
        for input in observations {
            learner.push((input, 1), (a * input + b, c * input + d)).unwrap();
        }
        learner.infer().unwrap()
    }

    fn program(coefficients: [i128; 4]) -> ProjectiveProgram {
        ProjectiveProgram::from_law(acquired(coefficients, [2, 3, 4, 5]))
    }

    fn assert_exact(plan: &ProjectiveSegmentPlan, literal: &ProjectiveProgram) {
        let mut results = plan.values();
        for index in 0..plan.input().point_count() {
            assert_eq!(results.len(), plan.input().point_count() - index);
            let input = plan.input().point(index).unwrap();
            let value = literal.evaluate_rational(input.0, input.1);
            assert_eq!(plan.value_at(index), Some(value));
            assert_eq!(results.next(), Some(value));
        }
        assert_eq!(results.next(), None);
        assert_eq!(results.next(), None);
        assert_eq!(plan.value_at(plan.input().point_count()), None);
    }

    #[test]
    fn raw_current_points_must_be_the_entire_affine_segment() {
        let points = [(15, 9), (9, 6), (3, 3), (-3, 0)];
        assert_eq!(
            ProjectiveSegment::from_points(&points),
            Err(ProjectiveSegmentError::NonPositiveDenominator)
        );
        let segment = ProjectiveSegment::from_points(&points[..3]).unwrap();
        assert_eq!(segment.point(2), Some((3, 3)));
        assert_eq!(segment.point(3), None);
        assert_eq!(
            ProjectiveSegment::from_points(&[(1, 2), (2, 3), (3, 5), (4, 5)]),
            Err(ProjectiveSegmentError::NonAffine)
        );
        assert_eq!(
            ProjectiveSegment::from_endpoints((1, 1), (2, 1), 1),
            Err(ProjectiveSegmentError::NonAffine)
        );
        assert_eq!(
            ProjectiveSegment::from_endpoints((1, 1), (2, 1), 3),
            Err(ProjectiveSegmentError::NonAffine)
        );
        assert_eq!(
            ProjectiveSegment::from_points(&[]),
            Err(ProjectiveSegmentError::Empty)
        );
        assert_eq!(
            ProjectiveSegment::from_step((i128::MAX, 1), (1, 0), 2),
            Err(ProjectiveSegmentError::EndpointOverflow)
        );
        let span = ProjectiveSegment::from_step((-i128::MAX, 1), (i128::MAX, 0), 3).unwrap();
        assert_eq!(span.point(2), Some((i128::MAX, 1)));
        let two = ProjectiveSegment::from_points(&[(i128::MIN, 1), (i128::MAX, 1)]).unwrap();
        assert_eq!(two.point(0), Some((i128::MIN, 1)));
        assert_eq!(two.point(1), Some((i128::MAX, 1)));
    }

    #[test]
    fn signed_cancellation_can_certify_inputs_outside_directional_proof() {
        let literal = program([1, 0, 0, 1])
            .followed_by(acquired([1, -1, 0, 1], [2, 3, 4, 5]))
            .unwrap();
        let inputs = ProjectiveSegment::from_step(
            (i128::MAX, i128::MAX - 1), (-1, -1), 8,
        ).unwrap();
        let directional = ProjectiveDirectionalPlan::compile(&literal).unwrap();
        let compiled = ProjectiveSegmentPlan::compile(&literal, inputs).unwrap();
        assert_eq!(compiled.pole_indices(), []);
        for index in 0..8 {
            let (n, d) = inputs.point(index).unwrap();
            assert_eq!(directional.eligible_rational(n, d), Ok(false));
            assert_eq!(compiled.value_at(index), Some(Ok((1, d))));
        }
        assert_exact(&compiled, &literal);
    }

    #[test]
    fn eight_acquired_steps_preserve_wide_sparse_segment_outputs() {
        let wide = i128::MAX - 8191;
        for (law, inputs) in [
            ([2, 0, 0, 1], ProjectiveSegment::from_step((1, wide), (0, 1), 8192).unwrap()),
            ([1, 0, 0, 2], ProjectiveSegment::from_step((wide, 1), (1, 0), 8192).unwrap()),
        ] {
            let primitive = acquired(law, [2, 3, 4, 5]);
            let mut literal = ProjectiveProgram::from_law(primitive);
            for _ in 1..MAX_PROJECTIVE_PROGRAM_STEPS {
                literal = literal.followed_by(primitive).unwrap();
            }
            let compiled = ProjectiveSegmentPlan::compile(&literal, inputs).unwrap();
            assert_exact(&compiled, &literal);
        }
    }

    #[test]
    fn results_normalize_varying_denominators_and_both_signs() {
        let literal = program([1, 1, 0, 1])
            .followed_by(acquired([0, 1, 1, 0], [2, 3, 4, 5]))
            .unwrap();
        for (first, step) in [((-15, 3), (4, 1)), ((13, 10), (-4, -1))] {
            let inputs = ProjectiveSegment::from_step(first, step, 8).unwrap();
            assert_exact(&ProjectiveSegmentPlan::compile(&literal, inputs).unwrap(), &literal);
        }
    }

    #[test]
    fn wide_sign_crossing_and_prefix_poles_survive_algebraic_cancellation() {
        let reciprocal = acquired([0, 1, 1, 0], [2, 3, 4, 5]);
        let literal = ProjectiveProgram::from_law(reciprocal).followed_by(reciprocal).unwrap();
        let width = i128::MAX;
        let cases: [(Pair, Pair, usize, &[usize]); 7] = [
            ((-width, 1), (width, 1), 3, &[1]),
            ((width, 1), (-width, 1), 3, &[1]),
            ((-width, 1), (width, 1), 2, &[]),
            ((0, 1), (3, 1), 4, &[0]),
            ((-3, 1), (0, 1), 4, &[3]),
            ((-3, 1), (3, 1), 4, &[]),
            ((2, 1), (2, 1), 1, &[]),
        ];
        for (first, last, count, pole_indices) in cases {
            let inputs = ProjectiveSegment::from_endpoints(first, last, count).unwrap();
            let compiled = ProjectiveSegmentPlan::compile(&literal, inputs).unwrap();
            assert!(!compiled.all_poles());
            assert_eq!(compiled.pole_indices(), pole_indices);
            assert_exact(&compiled, &literal);
        }
        for count in [1, 16] {
            let inputs = ProjectiveSegment::from_step((0, 1), (0, 1), count).unwrap();
            let compiled = ProjectiveSegmentPlan::compile(&literal, inputs).unwrap();
            assert!(compiled.all_poles());
            assert_eq!(compiled.pole_indices(), []);
            assert_exact(&compiled, &literal);
        }
    }

    #[test]
    fn reports_distinct_sorted_poles_from_different_prefixes() {
        // After 1/x, 1/(x-1) has a second pole at original x=1.
        let literal = program([0, 1, 1, 0])
            .followed_by(acquired([0, 1, 1, -1], [2, 3, 4, 5]))
            .unwrap();
        let inputs = ProjectiveSegment::from_step((2, 1), (-1, 0), 5).unwrap();
        let compiled = ProjectiveSegmentPlan::compile(&literal, inputs).unwrap();
        assert_eq!(compiled.pole_indices(), [1, 2]);
        assert_exact(&compiled, &literal);
    }

    #[test]
    fn proof_refusal_preserves_exact_checked_fallback_and_error_precedence() {
        let double = program([2, 0, 0, 1]);
        let maximum = i128::MAX;
        let reducible = ProjectiveSegment::from_endpoints((maximum - 1, maximum - 1), (maximum, maximum), 2).unwrap();
        assert_eq!(ProjectiveSegmentPlan::compile(&double, reducible), Err(ProjectiveSegmentError::Unproved));
        for index in 0..2 {
            let (n, d) = reducible.point(index).unwrap();
            assert_eq!(double.evaluate_rational(n, d), Ok((2, 1)));
        }

        // The later exact pole at -MAX cannot precede the overflowing
        // product from the first law. Use a fixed internal boundary fixture
        // because acquiring its matrix from large observations is separate.
        let literal = double.followed_by(ProjectiveLaw { coefficients: [0, 1, 1, maximum] }).unwrap();
        let input = (-maximum, 2);
        let segment = ProjectiveSegment::from_endpoints(input, input, 1).unwrap();
        assert_eq!(ProjectiveSegmentPlan::compile(&literal, segment), Err(ProjectiveSegmentError::Unproved));
        assert_eq!(literal.evaluate_rational(input.0, input.1), Err(ProjectiveError::Overflow));
    }
}
