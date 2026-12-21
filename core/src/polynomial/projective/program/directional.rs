//! Directional exact bounds for the checked partial program contract.
use super::{evaluate_compiled, finite_pole, has_power_of_two_determinant, ProjectiveProgram, MAX_PROJECTIVE_PROGRAM_STEPS};
use crate::polynomial::projective::{coordinate, product, Fraction, ProjectiveError, ProjectiveLaw};

pub const MAX_PROJECTIVE_GUARD_ROWS: usize = 2 * MAX_PROJECTIVE_PROGRAM_STEPS + 2;
const LIMIT: u128 = i128::MAX as u128;
const CLIP: u128 = LIMIT + 1;

// For nonnegative integer coordinates, clipping a coefficient at LIMIT+1
// preserves the truth of coefficient*x + other*y <= LIMIT. A coordinate is
// zero or at least one, so a larger nonzero term can never pass the bound.
fn clipped_sum(a: u128, b: u128, c: u128, d: u128) -> u128 {
    a.saturating_mul(c).saturating_add(b.saturating_mul(d)).min(CLIP)
}

fn directional_row(a: i128, b: i128, [e, f, g, h]: [i128; 4]) -> (u128, u128) {
    let (a, b) = (a.unsigned_abs(), b.unsigned_abs());
    (
        clipped_sum(a, b, e.unsigned_abs(), g.unsigned_abs()),
        clipped_sum(a, b, f.unsigned_abs(), h.unsigned_abs()),
    )
}

fn dominates(a: (u128, u128), b: (u128, u128)) -> bool {
    a.0 >= b.0 && a.1 >= b.1
}

fn retain_bound(
    bounds: &mut [(u128, u128); MAX_PROJECTIVE_GUARD_ROWS],
    length: &mut usize,
    bound: (u128, u128),
) {
    if bounds[..*length].iter().any(|&prior| dominates(prior, bound)) {
        return;
    }
    // At most two input bounds per actual step and two final bounds are
    // ever inserted. Drop every constraint implied by this new one.
    let mut position = 0;
    while position < *length {
        if dominates(bound, bounds[position]) {
            *length -= 1;
            bounds[position] = bounds[*length];
        } else {
            position += 1;
        }
    }
    bounds[*length] = bound;
    *length += 1;
}

/// A separately compiled proof for unbalanced normalized rational coordinates.
/// The original eight-step program is retained, including every partial
/// operation, exact prefix pole and its checked execution behavior. Bounds
/// are a nondominated set of two-coordinate nonnegative row constraints.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectiveDirectionalPlan {
    program: ProjectiveProgram,
    final_law: ProjectiveLaw,
    poles: [(i128, i128); MAX_PROJECTIVE_PROGRAM_STEPS],
    pole_count: usize,
    bounds: [(u128, u128); MAX_PROJECTIVE_GUARD_ROWS],
    bound_count: usize,
    symmetric_bound: u128,
    power_of_two_determinant: bool,
}

impl ProjectiveDirectionalPlan {
    pub fn compile(program: &ProjectiveProgram) -> Result<Self, ProjectiveError> {
        let mut matrix = [1, 0, 0, 1];
        let mut poles = [(0, 1); MAX_PROJECTIVE_PROGRAM_STEPS];
        let mut pole_count = 0;
        let mut bounds = [(0, 0); MAX_PROJECTIVE_GUARD_ROWS];
        let mut bound_count = 0;

        for law in program.steps() {
            let [a, b, c, d] = law.coefficients();
            // Both magnitudes of a normalized finite prefix are bounded by
            // its primitive absolute matrix applied to the original
            // magnitudes; fraction reduction cannot increase either.
            for bound in [directional_row(a, b, matrix), directional_row(c, d, matrix)] {
                retain_bound(&mut bounds, &mut bound_count, bound);
            }

            matrix = product(law.coefficients(), matrix)?;
            let [_, _, c, d] = matrix;
            if c != 0 {
                let root = finite_pole(c, d)?;
                if !poles[..pole_count].contains(&root) {
                    poles[pole_count] = root;
                    pole_count += 1;
                }
            }
        }

        // Check the final compiled evaluator as well as each primitive.
        let [a, b, c, d] = matrix;
        for bound in [(a.unsigned_abs(), b.unsigned_abs()), (c.unsigned_abs(), d.unsigned_abs())] {
            retain_bound(&mut bounds, &mut bound_count, bound);
        }
        let symmetric_max = bounds[..bound_count]
            .iter()
            .map(|&(a, b)| a.saturating_add(b).min(CLIP))
            .max()
            .unwrap_or(1)
            .max(1);
        poles[..pole_count].sort_unstable();
        bounds[..bound_count].sort_unstable();

        Ok(Self {
            program: *program,
            final_law: ProjectiveLaw { coefficients: matrix },
            poles,
            pole_count,
            bounds,
            bound_count,
            symmetric_bound: LIMIT / symmetric_max,
            power_of_two_determinant: has_power_of_two_determinant(matrix),
        })
    }

    pub const fn matrix(&self) -> [i128; 4] {
        self.final_law.coefficients()
    }

    pub fn poles(&self) -> &[(i128, i128)] {
        &self.poles[..self.pole_count]
    }

    /// Lexicographic canonical nondominated pairs for the predicate
    /// alpha*abs(numerator) + beta*denominator <= i128::MAX on the
    /// normalized coordinate. Coefficients are clipped at i128::MAX+1.
    pub fn bounds(&self) -> &[(u128, u128)] {
        &self.bounds[..self.bound_count]
    }

    /// Constant-time square within the directional proof region. A zero
    /// square can still admit inputs along a sparse direction.
    pub const fn safe_bound(&self) -> u128 {
        self.symmetric_bound
    }

    fn eligible_fraction(&self, input: Fraction) -> bool {
        let u = input.n.unsigned_abs();
        let v = input.d as u128;
        u.max(v) <= self.symmetric_bound
            || self.bounds().iter().all(|&(a, b)| clipped_sum(a, b, u, v) <= LIMIT)
    }

    /// The actual proof predicate, independent of whether the input is a
    /// pole. Invalid or unrepresentable original coordinates are explicit.
    pub fn eligible_rational(&self, numerator: i128, denominator: i128) -> Result<bool, ProjectiveError> {
        Ok(self.eligible_fraction(coordinate((numerator, denominator))?))
    }

    pub fn evaluate_rational(
        &self,
        numerator: i128,
        denominator: i128,
    ) -> Result<(i128, i128), ProjectiveError> {
        let input = coordinate((numerator, denominator))?;
        let value = if self.eligible_fraction(input) {
            if self.poles().binary_search(&(input.n, input.d)).is_ok() {
                return Err(ProjectiveError::Pole);
            }
            evaluate_compiled(&self.final_law, input, self.power_of_two_determinant)?
        } else {
            // A previous checked overflow may occur before a mathematical
            // hole. The original program retains that exact precedence.
            self.program.evaluate_fraction(input)?
        };
        Ok((value.n, value.d))
    }
}
