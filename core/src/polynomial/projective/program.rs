use super::{coordinate, gcd, negate, product, Fraction, ProjectiveError, ProjectiveLaw};

mod directional;
pub use directional::{MAX_PROJECTIVE_GUARD_ROWS, ProjectiveDirectionalPlan};
mod segment;
pub use segment::{ProjectiveSegment, ProjectiveSegmentError, ProjectiveSegmentPlan, ProjectiveSegmentValues};

pub const MAX_PROJECTIVE_PROGRAM_STEPS: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectiveProgramLengthError;

/// A sequence of previously acquired, individually invertible rational laws.
/// The original sequence defines its checked arithmetic and partial domain.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectiveProgram {
    steps: [ProjectiveLaw; MAX_PROJECTIVE_PROGRAM_STEPS],
    length: usize,
}

impl ProjectiveProgram {
    pub fn from_law(law: ProjectiveLaw) -> Self {
        Self {
            steps: [law; MAX_PROJECTIVE_PROGRAM_STEPS],
            length: 1,
        }
    }

    pub fn followed_by(&self, law: ProjectiveLaw) -> Result<Self, ProjectiveProgramLengthError> {
        if self.length == self.steps.len() {
            return Err(ProjectiveProgramLengthError);
        }
        let mut next = *self;
        next.steps[next.length] = law;
        next.length += 1;
        Ok(next)
    }

    pub fn steps(&self) -> &[ProjectiveLaw] {
        &self.steps[..self.length]
    }

    fn evaluate_fraction(&self, mut input: Fraction) -> Result<Fraction, ProjectiveError> {
        for law in self.steps() {
            input = law.evaluate_fraction(input)?;
        }
        Ok(input)
    }

    pub fn evaluate_rational(
        &self,
        numerator: i128,
        denominator: i128,
    ) -> Result<(i128, i128), ProjectiveError> {
        let value = self.evaluate_fraction(coordinate((numerator, denominator))?)?;
        Ok((value.n, value.d))
    }
}

// Reduce magnitudes before restoring the sign, so negating a coefficient
// equal to MIN never discards a representable root.
fn finite_pole(c: i128, d: i128) -> Result<(i128, i128), ProjectiveError> {
    let divisor = gcd(c.unsigned_abs(), d.unsigned_abs());
    let numerator = d.unsigned_abs() / divisor;
    let denominator = i128::try_from(c.unsigned_abs() / divisor)
        .map_err(|_| ProjectiveError::Overflow)?;
    let negative = (c < 0) == (d < 0);
    if negative && numerator == 1 << 127 {
        return Ok((i128::MIN, denominator));
    }
    let numerator = i128::try_from(numerator).map_err(|_| ProjectiveError::Overflow)?;
    Ok((if negative { -numerator } else { numerator }, denominator))
}

// Bound the complete sum of absolute products. This simultaneously bounds
// each checked multiplication and the following signed addition.
fn magnitude_bound(a: i128, b: i128, n: u128, d: u128) -> Result<u128, ProjectiveError> {
    a.unsigned_abs()
        .checked_mul(n)
        .and_then(|left| b.unsigned_abs().checked_mul(d).and_then(|right| left.checked_add(right)))
        .ok_or(ProjectiveError::Overflow)
}

fn row_bounds(matrix: [i128; 4], n: u128, d: u128) -> Result<(u128, u128), ProjectiveError> {
    let [a, b, c, e] = matrix;
    Ok((magnitude_bound(a, b, n, d)?, magnitude_bound(c, e, n, d)?))
}

fn has_power_of_two_determinant([a, b, c, d]: [i128; 4]) -> bool {
    a.checked_mul(d)
        .zip(b.checked_mul(c))
        .and_then(|(ad, bc)| ad.checked_sub(bc))
        .is_some_and(|value| value.unsigned_abs().is_power_of_two())
}

fn evaluate_compiled(
    law: &ProjectiveLaw,
    input: Fraction,
    power_of_two_determinant: bool,
) -> Result<Fraction, ProjectiveError> {
    if !power_of_two_determinant {
        return law.evaluate_fraction(input);
    }
    let (mut n, mut d) = law.evaluate_pair(input)?;
    // The adjugate maps this pair to det(M) times the primitive input.
    // Its common divisor therefore divides det(M) and is a power of two.
    if (n | d) & 1 == 0 {
        let shift = (n | d).trailing_zeros();
        n >>= shift;
        d >>= shift;
    }
    if d < 0 {
        n = negate(n)?;
        d = negate(d)?;
    }
    Ok(Fraction { n, d })
}

/// Optional exact compilation of a partial projective program. Prefix poles
/// are retained even when subsequent matrix multiplication cancels them.
/// The checked sequential evaluator remains authoritative outside a proved
/// symmetric integer-magnitude envelope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectivePlan {
    program: ProjectiveProgram,
    final_law: ProjectiveLaw,
    poles: [(i128, i128); MAX_PROJECTIVE_PROGRAM_STEPS],
    pole_count: usize,
    safe_bound: u128,
    power_of_two_determinant: bool,
}

impl ProjectivePlan {
    pub fn compile(program: &ProjectiveProgram) -> Result<Self, ProjectiveError> {
        let mut matrix = [1, 0, 0, 1];
        let mut poles = [(0, 1); MAX_PROJECTIVE_PROGRAM_STEPS];
        let mut pole_count = 0;
        let mut previous_bounds = (1, 1);
        let mut max_bound = 1;

        for law in program.steps() {
            // A normalized previous prefix has coordinate magnitudes at
            // most its primitive integer row norms times the initial
            // coordinate magnitude, because reducing a fraction cannot
            // increase either magnitude.
            let (n, d) = row_bounds(law.coefficients(), previous_bounds.0, previous_bounds.1)?;
            max_bound = max_bound.max(n).max(d);

            matrix = product(law.coefficients(), matrix)?;
            previous_bounds = row_bounds(matrix, 1, 1)?;
            let [_, _, c, d] = matrix;
            if c != 0 {
                let root = finite_pole(c, d)?;
                if !poles[..pole_count].contains(&root) {
                    poles[pole_count] = root;
                    pole_count += 1;
                }
            }
        }
        // Also bound the compiled evaluator itself, which can have larger
        // primitive coefficients than any individual sequential operation.
        max_bound = max_bound.max(previous_bounds.0).max(previous_bounds.1);
        poles[..pole_count].sort_unstable();
        Ok(Self {
            program: *program,
            final_law: ProjectiveLaw { coefficients: matrix },
            poles,
            pole_count,
            safe_bound: i128::MAX as u128 / max_bound,
            power_of_two_determinant: has_power_of_two_determinant(matrix),
        })
    }

    pub const fn matrix(&self) -> [i128; 4] {
        self.final_law.coefficients()
    }

    /// Canonical finite prefix roots, in lexicographic coordinate order.
    pub fn poles(&self) -> &[(i128, i128)] {
        &self.poles[..self.pole_count]
    }

    /// Fast evaluation is proved safe when both normalized input coordinate
    /// magnitudes are at most this bound. A zero bound uses only sequential
    /// evaluation for valid rational input.
    pub const fn safe_bound(&self) -> u128 {
        self.safe_bound
    }

    pub fn evaluate_rational(
        &self,
        numerator: i128,
        denominator: i128,
    ) -> Result<(i128, i128), ProjectiveError> {
        let input = coordinate((numerator, denominator))?;
        let magnitude = input.n.unsigned_abs().max(input.d as u128);
        let value = if magnitude > self.safe_bound {
            // A real arithmetic refusal may precede a mathematical pole.
            // Preserve that order and exact bounded coverage.
            self.program.evaluate_fraction(input)?
        } else {
            if self.poles().binary_search(&(input.n, input.d)).is_ok() {
                return Err(ProjectiveError::Pole);
            }
            evaluate_compiled(&self.final_law, input, self.power_of_two_determinant)?
        };
        Ok((value.n, value.d))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiled_dyadic_normalization_matches_checked_fraction() {
        for matrix in [
            [1, 0, 0, 1],
            [1, 0, 0, -1],
            [2, 0, 0, 1],
            [0, 2, 1, 0],
            [3, 1, 1, 3],
            [1, 0, 0, i128::MIN],
        ] {
            assert!(has_power_of_two_determinant(matrix));
            let law = ProjectiveLaw { coefficients: matrix };
            for (n, d) in (-12..=12).flat_map(|n| (-12..=12).map(move |d| (n, d))).chain([
                (i128::MIN, 1), (i128::MAX, 1), (i128::MIN, i128::MIN),
                (i128::MAX, i128::MIN), (0, i128::MIN),
            ]) {
                if let Ok(input) = coordinate((n, d)) {
                    assert_eq!(evaluate_compiled(&law, input, true), law.evaluate_fraction(input));
                }
            }
        }
        assert!(!has_power_of_two_determinant([3, 0, 0, 1]));
        assert!(!has_power_of_two_determinant([i128::MAX, 0, 0, 2]));
    }

    #[test]
    fn both_plan_entry_points_keep_literal_domain_and_overflow() {
        let reciprocal_gain = ProjectiveLaw { coefficients: [0, 1, 2, 0] };
        let reciprocal = ProjectiveLaw { coefficients: [0, 1, 1, 0] };
        let program = ProjectiveProgram::from_law(reciprocal_gain).followed_by(reciprocal).unwrap();
        let compiled = ProjectivePlan::compile(&program).unwrap();
        let directional = ProjectiveDirectionalPlan::compile(&program).unwrap();
        for input in [
            (0, 3), (1, 0), (2, 3), (-2, -3), (6, 3), (1, 2),
            (i128::MAX, 1), (i128::MIN, 1), (i128::MIN, i128::MIN),
        ] {
            let literal = program.evaluate_rational(input.0, input.1);
            assert_eq!(compiled.evaluate_rational(input.0, input.1), literal);
            assert_eq!(directional.evaluate_rational(input.0, input.1), literal);
        }
    }
}
