//! Exact minimum-degree discovery within the supplied polynomial family
//! of degree <= 2. Four distinct inputs are required for finite-population
//! certification; an unseen-input evaluation is conditional.
use crate::affine::Error;

mod composition_prefix;
pub use composition_prefix::{CompositionCompilationError, CompositionPrefixPlan};
mod equivalence;
pub use equivalence::{CompositionCandidate, CompositionEquivalenceCertificate, CompositionEquivalenceSearch};
mod projective;
pub use projective::{ProjectiveSegment, ProjectiveSegmentError, ProjectiveSegmentPlan, ProjectiveSegmentValues};
pub use projective::{find_projective_donor_codebook, infer_projective_calibrations, projective_roster_reflection, MAX_PROJECTIVE_CALIBRATION_ASSIGNMENTS, MAX_PROJECTIVE_ROSTER_LAWS, MAX_PROJECTIVE_ROSTER_PROBES, ProjectiveAffineCalibration, ProjectiveCalibratedCodebook, ProjectiveCalibrationAssignment, ProjectiveCalibrationInquiry, ProjectiveCalibrationStatus, ProjectiveCandidateProposal, ProjectiveConditionalMatch, ProjectiveDonorCodebook, ProjectiveReflectionStatus, ProjectiveRosterError};
pub use projective::{MAX_PROJECTIVE_GUARD_ROWS, MAX_PROJECTIVE_PROGRAM_STEPS, PROJECTIVE_CANDIDATE_ENVELOPE_BYTES, ProjectiveCandidatePermit, ProjectiveDirectionalPlan, ProjectiveError, ProjectiveLaw, ProjectiveLearner, ProjectivePlan, ProjectiveProgram, ProjectiveProgramLengthError, ProjectiveTransferError, ProjectiveTransferInstance, ProjectiveTransferInspection, ProjectiveTransferOrigin};

fn add(a: i128, b: i128) -> Result<i128, Error> {
    a.checked_add(b).ok_or(Error::Overflow)
}
fn sub(a: i128, b: i128) -> Result<i128, Error> {
    a.checked_sub(b).ok_or(Error::Overflow)
}
fn mul(a: i128, b: i128) -> Result<i128, Error> {
    a.checked_mul(b).ok_or(Error::Overflow)
}
fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Fraction {
    n: i128,
    d: i128,
}
impl Fraction {
    const fn integer(n: i128) -> Self {
        Self { n, d: 1 }
    }
    fn new(mut n: i128, mut d: i128) -> Result<Self, Error> {
        if d == 0 {
            return Err(Error::Underdetermined);
        }
        // Reduce magnitude before sign normalization (including i128::MIN).
        let divisor = gcd(n.unsigned_abs(), d.unsigned_abs());
        if divisor == 1 << 127 {
            return Ok(Self::integer(if n == 0 { 0 } else { 1 }));
        }
        n /= divisor as i128;
        d /= divisor as i128;
        if d < 0 {
            n = n.checked_neg().ok_or(Error::Overflow)?;
            d = d.checked_neg().ok_or(Error::Overflow)?;
        }
        Ok(Self { n, d })
    }
    fn sum(self, rhs: Self, subtract: bool) -> Result<Self, Error> {
        let g = gcd(self.d as u128, rhs.d as u128) as i128;
        let a = mul(self.n, rhs.d / g)?;
        let b = mul(rhs.n, self.d / g)?;
        Self::new(
            if subtract { sub(a, b)? } else { add(a, b)? },
            mul(self.d, rhs.d / g)?,
        )
    }
    fn scale(self, factor: i128) -> Result<Self, Error> {
        let g = gcd(factor.unsigned_abs(), self.d as u128) as i128;
        Self::new(mul(self.n, factor / g)?, self.d / g)
    }
    fn product(self, rhs: Self) -> Result<Self, Error> {
        let left = gcd(self.n.unsigned_abs(), rhs.d as u128) as i128;
        let right = gcd(rhs.n.unsigned_abs(), self.d as u128) as i128;
        Self::new(
            mul(self.n / left, rhs.n / right)?,
            mul(self.d / right, rhs.d / left)?,
        )
    }
    fn divided_by(self, divisor: i128) -> Result<Self, Error> {
        let g = gcd(self.n.unsigned_abs(), divisor.unsigned_abs());
        if g == 0 || divisor == 0 {
            return Err(Error::Underdetermined);
        }
        if g == 1 << 127 {
            return Ok(Self {
                n: if self.n == 0 { 0 } else { 1 },
                d: if self.n == 0 { 1 } else { self.d },
            });
        }
        Self::new(self.n / g as i128, mul(self.d, divisor / g as i128)?)
    }
}

/// Canonical operation y=(a*x*x + b*x + c)/d (positive denominator).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Law {
    coefficients: [i128; 4],
}
impl Law {
    /// A constant has degree upper bound zero, including the zero law.
    pub fn degree_upper_bound(&self) -> u16 {
        let [a, b, _, _] = self.coefficients;
        if a != 0 { 2 } else if b != 0 { 1 } else { 0 }
    }

    fn from_terms(terms: [Fraction; 3]) -> Result<Self, Error> {
        let mut denominator = 1;
        for term in terms {
            let g = gcd(denominator as u128, term.d as u128) as i128;
            denominator = mul(denominator / g, term.d)?;
        }
        let [a, b, c] = terms;
        Ok(Self {
            coefficients: [
                mul(a.n, denominator / a.d)?,
                mul(b.n, denominator / b.d)?,
                mul(c.n, denominator / c.d)?,
                denominator,
            ],
        })
    }
    pub const fn coefficients(&self) -> [i128; 4] {
        self.coefficients
    }
    pub const fn degree(&self) -> u8 {
        let [a, b, _, _] = self.coefficients;
        if a != 0 {
            2
        } else if b != 0 {
            1
        } else {
            0
        }
    }
    pub fn evaluate(&self, x: i128) -> Result<(i128, i128), Error> {
        let [a, b, c, d] = self.coefficients;
        let value = Fraction::new(add(mul(add(mul(a, x)?, b)?, x)?, c)?, d)?;
        Ok((value.n, value.d))
    }
    fn evaluate_fraction(&self, x: Fraction) -> Result<Fraction, Error> {
        let [a, b, c, d] = self.coefficients;
        Fraction::new(a, d)?
            .product(x)?
            .sum(Fraction::new(b, d)?, false)?
            .product(x)?
            .sum(Fraction::new(c, d)?, false)
    }
    /// Evaluate the acquired law on an exact rational input. The result is
    /// reduced and is never rounded. Arithmetic exhaustion is explicit.
    pub fn evaluate_rational(
        &self,
        numerator: i128,
        denominator: i128,
    ) -> Result<(i128, i128), Error> {
        let result = self.evaluate_fraction(Fraction::new(numerator, denominator)?)?;
        Ok((result.n, result.d))
    }
    pub fn matches(&self, x: i128, y: i128) -> Result<bool, Error> {
        Ok(self.evaluate(x)? == (y, 1))
    }
}

const VOCABULARY_LIMIT: usize = 8;
pub const MAX_PROGRAM_STEPS: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProgramLengthError;

/// An immutable exact sequence of previously acquired polynomial operations.
/// The acquired coefficient arrays are retained directly; evaluation never
/// expands the degree or rounds an intermediate rational value. The host
/// remains responsible for provenance and current applicability of each law.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompositionProgram {
    steps: [Law; MAX_PROGRAM_STEPS],
    length: usize,
}

impl CompositionProgram {
    pub fn from_law(law: Law) -> Self {
        Self {
            steps: [law; MAX_PROGRAM_STEPS],
            length: 1,
        }
    }

    pub fn steps(&self) -> &[Law] {
        &self.steps[..self.length]
    }

    /// For rational polynomial composition, degrees multiply. A constant
    /// at any step makes the entire program constant as a mathematical law.
    pub fn degree_upper_bound(&self) -> u16 {
        self.steps().iter().map(Law::degree_upper_bound).product()
    }

    /// Apply this sequence and then the complete following sequence. Capacity
    /// exhaustion is explicit; no truncation or inferred simplification occurs.
    pub fn followed_by(&self, following: &Self) -> Result<Self, ProgramLengthError> {
        let length = self.length + following.length;
        if length > MAX_PROGRAM_STEPS {
            return Err(ProgramLengthError);
        }
        let mut result = *self;
        result.steps[self.length..length].copy_from_slice(following.steps());
        result.length = length;
        Ok(result)
    }

    fn evaluate_fraction(&self, mut input: Fraction) -> Result<Fraction, Error> {
        for operation in self.steps() {
            input = operation.evaluate_fraction(input)?;
        }
        Ok(input)
    }

    pub fn evaluate_rational(
        &self,
        numerator: i128,
        denominator: i128,
    ) -> Result<(i128, i128), Error> {
        let result = self.evaluate_fraction(Fraction::new(numerator, denominator)?)?;
        Ok((result.n, result.d))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompositionError {
    InvalidVocabularySize,
    Arithmetic(Error),
}

impl From<Error> for CompositionError {
    fn from(value: Error) -> Self {
        Self::Arithmetic(value)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompositionEvidence {
    pub accepted_observations: u64,
    /// Bit i denotes acquired law i applied directly.
    pub direct_positions: u8,
    /// Bit 8*i+j denotes acquired law j after acquired law i.
    pub composed_positions: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompositionPrediction {
    Insufficient,
    Contradicted,
    Ambiguous,
    Conditional { numerator: i128, denominator: i128 },
}

/// Exact search over acquired single laws and all ordered two-law programs.
/// The composition grammar is supplied and the laws must have been acquired
/// separately. Their immutable order is the identity of the current vocabulary.
/// A host authenticates the laws, their applicability and actual observations.
pub struct CompositionSearch<'a> {
    vocabulary: Vocabulary<'a>,
    evidence: CompositionEvidence,
}

enum Vocabulary<'a> {
    Laws(&'a [Law]),
    Programs(&'a [CompositionProgram]),
    Compiled(&'a CompositionPrefixPlan<'a>),
}

impl Vocabulary<'_> {
    fn len(&self) -> usize {
        match self {
            Self::Laws(laws) => laws.len(),
            Self::Programs(programs) => programs.len(),
            Self::Compiled(plan) => plan.vocabulary().len(),
        }
    }

    fn length(&self, index: usize) -> usize {
        match self {
            Self::Laws(_) => 1,
            Self::Programs(programs) => programs[index].length,
            Self::Compiled(plan) => plan.vocabulary()[index].length,
        }
    }

    fn program(&self, index: usize) -> CompositionProgram {
        match self {
            Self::Laws(laws) => CompositionProgram::from_law(laws[index]),
            Self::Programs(programs) => programs[index],
            Self::Compiled(plan) => plan.vocabulary()[index],
        }
    }

    fn evaluate(&self, index: usize, input: Fraction) -> Result<Fraction, Error> {
        match self {
            Self::Laws(laws) => laws[index].evaluate_fraction(input),
            Self::Programs(programs) => programs[index].evaluate_fraction(input),
            Self::Compiled(plan) => plan.vocabulary()[index].evaluate_fraction(input),
        }
    }
}

enum Position {
    Direct(u8),
    Composed(u64),
}

impl<'a> CompositionSearch<'a> {
    pub fn new(vocabulary: &'a [Law]) -> Result<Self, CompositionError> {
        Self::with_vocabulary(Vocabulary::Laws(vocabulary))
    }

    /// Build a new search from earlier acquired executable programs. Only
    /// capacity-valid ordered pairs enter the new current candidate set.
    pub fn from_programs(vocabulary: &'a [CompositionProgram]) -> Result<Self, CompositionError> {
        Self::with_vocabulary(Vocabulary::Programs(vocabulary))
    }

    /// Use an immutable shared-prefix execution plan for the same exact
    /// program vocabulary. The caller can reuse the plan across searches.
    pub fn from_compiled(plan: &'a CompositionPrefixPlan<'a>) -> Result<Self, CompositionError> {
        Self::with_vocabulary(Vocabulary::Compiled(plan))
    }

    fn with_vocabulary(vocabulary: Vocabulary<'a>) -> Result<Self, CompositionError> {
        let size = vocabulary.len();
        if !(1..=VOCABULARY_LIMIT).contains(&size) {
            return Err(CompositionError::InvalidVocabularySize);
        }
        let direct_positions = ((1u16 << size) - 1) as u8;
        let mut composed_positions = 0;
        for i in 0..size {
            for j in 0..size {
                if vocabulary.length(i) + vocabulary.length(j) <= MAX_PROGRAM_STEPS {
                    composed_positions |= 1u64 << (VOCABULARY_LIMIT * i + j);
                }
            }
        }
        Ok(Self {
            vocabulary,
            evidence: CompositionEvidence {
                accepted_observations: 0,
                direct_positions,
                composed_positions,
            },
        })
    }

    pub fn evidence(&self) -> CompositionEvidence {
        self.evidence
    }

    /// Materialize a uniquely surviving current program for autonomous reuse
    /// as a vocabulary entry in a later search. Uniqueness is within the
    /// supplied capacity-valid positions and accepted observations, not proof
    /// of validity in a different task. Ambiguous provenance stays unresolved.
    pub fn unique_program(&self) -> Option<CompositionProgram> {
        let evidence = self.evidence;
        if evidence.accepted_observations == 0
            || evidence.direct_positions.count_ones() + evidence.composed_positions.count_ones()
                != 1
        {
            return None;
        }
        if evidence.direct_positions != 0 {
            return Some(
                self.vocabulary
                    .program(evidence.direct_positions.trailing_zeros() as usize),
            );
        }
        let position = evidence.composed_positions.trailing_zeros() as usize;
        let inner = self.vocabulary.program(position / VOCABULARY_LIMIT);
        let outer = self.vocabulary.program(position % VOCABULARY_LIMIT);
        inner.followed_by(&outer).ok()
    }

    /// Reuse each surviving inner operation's exact evaluation during this
    /// observation/query. No intermediate result persists across inputs.
    fn visit(
        &self,
        input: Fraction,
        mut visitor: impl FnMut(Position, Fraction),
    ) -> Result<(), Error> {
        if let Vocabulary::Compiled(plan) = &self.vocabulary {
            return plan.visit(input, self.evidence, visitor);
        }
        for i in 0..self.vocabulary.len() {
            let direct_bit = 1u8 << i;
            let shift = VOCABULARY_LIMIT * i;
            let outer_positions = (self.evidence.composed_positions >> shift) as u8;
            if self.evidence.direct_positions & direct_bit == 0 && outer_positions == 0 {
                continue;
            }
            let intermediate = self.vocabulary.evaluate(i, input)?;
            if self.evidence.direct_positions & direct_bit != 0 {
                visitor(Position::Direct(direct_bit), intermediate);
            }
            for j in 0..self.vocabulary.len() {
                if outer_positions & (1u8 << j) != 0 {
                    visitor(
                        Position::Composed(1u64 << (shift + j)),
                        self.vocabulary.evaluate(j, intermediate)?,
                    );
                }
            }
        }
        Ok(())
    }

    /// A current independently obtained pair eliminates precisely the
    /// contradicted executable candidates. An arithmetic refusal leaves the
    /// whole search unchanged rather than silently eliminating an unverified law.
    pub fn observe(
        &mut self,
        input: (i128, i128),
        output: (i128, i128),
    ) -> Result<(), CompositionError> {
        let input = Fraction::new(input.0, input.1)?;
        let expected = Fraction::new(output.0, output.1)?;
        self.observe_fraction(input, expected)
    }

    fn observe_fraction(&mut self, input: Fraction, expected: Fraction) -> Result<(), CompositionError> {
        let observed = self
            .evidence
            .accepted_observations
            .checked_add(1)
            .ok_or(Error::Overflow)?;
        let mut direct_positions = self.evidence.direct_positions;
        let mut composed_positions = self.evidence.composed_positions;
        self.visit(input, |position, value| {
            if value != expected {
                match position {
                    Position::Direct(bit) => direct_positions &= !bit,
                    Position::Composed(bit) => composed_positions &= !bit,
                }
            }
        })?;
        self.evidence = CompositionEvidence {
            accepted_observations: observed,
            direct_positions,
            composed_positions,
        };
        Ok(())
    }

    /// Return an unseen-input result only when all surviving programs agree.
    /// This remains conditional on the acquired vocabulary and exact current
    /// observations; even a unanimous finite model set may be wrong in a new task.
    /// The host tracks which input identities were observed; this search
    /// retains neither the input identities nor their numeric answers.
    pub fn predict(&self, input: (i128, i128)) -> Result<CompositionPrediction, CompositionError> {
        let input = Fraction::new(input.0, input.1)?;
        if self.evidence.accepted_observations == 0 {
            return Ok(CompositionPrediction::Insufficient);
        }
        let mut first = None;
        let mut ambiguous = false;
        self.visit(input, |_, value| {
            if let Some(previous) = first {
                ambiguous |= previous != value;
            } else {
                first = Some(value);
            }
        })?;
        Ok(match first {
            None => CompositionPrediction::Contradicted,
            Some(_) if ambiguous => CompositionPrediction::Ambiguous,
            Some(value) => CompositionPrediction::Conditional {
                numerator: value.n,
                denominator: value.d,
            },
        })
    }
}

/// Streaming candidate and exact certificate for accepted observations.
/// A refused observation is explicitly returned; the state remains atomic.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Learner {
    anchors: [(i128, i128); 3],
    distinct: u8,
    supported: bool,
    law: Option<Law>,
}
impl Learner {
    pub fn push(&mut self, x: i128, y: i128) -> Result<(), Error> {
        if let Some(&(_, prior)) = self.anchors[..self.distinct as usize]
            .iter()
            .find(|(p, _)| *p == x)
        {
            return if y == prior {
                Ok(())
            } else {
                Err(Error::Inconsistent)
            };
        }
        if self.distinct == 3 {
            // Three distinct pairs fix the maximal family. An additional
            // distinct witness is mandatory, and every later pair must match.
            if !self.law.ok_or(Error::Insufficient)?.matches(x, y)? {
                return Err(Error::Inconsistent);
            }
            self.supported = true;
            return Ok(());
        }
        let mut next = *self;
        next.anchors[self.distinct as usize] = (x, y);
        next.distinct += 1;
        let zero = Fraction::integer(0);
        let [(x0, y0), (x1, y1), (x2, y2)] = next.anchors;
        let law = match next.distinct {
            1 => Law::from_terms([zero, zero, Fraction::integer(y0)])?,
            2 => {
                let slope = Fraction::new(sub(y1, y0)?, sub(x1, x0)?)?;
                Law::from_terms([
                    zero,
                    slope,
                    Fraction::integer(y0).sum(slope.scale(x0)?, true)?,
                ])?
            }
            _ => {
                let prior = self.law.ok_or(Error::Insufficient)?;
                if prior.matches(x2, y2)? {
                    prior
                } else {
                    // Newton divided differences require no prechosen degree
                    // or supplied coefficient. Expand only the acquired law.
                    let first = Fraction::new(sub(y1, y0)?, sub(x1, x0)?)?;
                    let second = Fraction::new(sub(y2, y1)?, sub(x2, x1)?)?;
                    let a = second.sum(first, true)?.divided_by(sub(x2, x0)?)?;
                    let b = first.sum(a.scale(x0)?, true)?.sum(a.scale(x1)?, true)?;
                    let c = Fraction::integer(y0)
                        .sum(first.scale(x0)?, true)?
                        .sum(a.scale(x0)?.scale(x1)?, false)?;
                    Law::from_terms([a, b, c])?
                }
            }
        };
        next.law = Some(law);
        *self = next;
        Ok(())
    }
    /// Provisional degree for observability. It is not certified evidence.
    pub fn candidate_degree(&self) -> Option<u8> {
        self.law.map(|law| law.degree())
    }
    pub fn infer(&self) -> Result<Law, Error> {
        if !self.supported {
            return Err(Error::Insufficient);
        }
        self.law.ok_or(Error::Insufficient)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn learn(rows: &[(i128, i128)]) -> Result<Law, Error> {
        let mut state = Learner::default();
        for &(x, y) in rows {
            state.push(x, y)?;
        }
        state.infer()
    }
    #[test]
    fn discovers_degree_and_revises_provisional_candidates() {
        let mut state = Learner::default();
        for (x, y, degree) in [(0, 3, 0), (2, 3, 0), (4, 11, 2), (6, 27, 2)] {
            state.push(x, y).unwrap();
            assert_eq!(state.candidate_degree(), Some(degree));
            if x < 6 {
                assert_eq!(state.infer(), Err(Error::Insufficient));
            }
        }
        let law = state.infer().unwrap();
        assert_eq!(law.coefficients(), [1, -2, 3, 1]);
        assert_eq!(law.evaluate(-7), Ok((66, 1)));
        assert_eq!(
            learn(&[(-2, 7), (0, 7), (3, 7), (8, 7)])
                .unwrap()
                .coefficients(),
            [0, 0, 7, 1]
        );
        assert_eq!(
            learn(&[(-3, 5), (1, -1), (3, -4), (7, -10)])
                .unwrap()
                .coefficients(),
            [0, -3, 1, 2]
        );
        let rational = learn(&[(-3, 3), (0, 0), (3, -3), (6, -6)]).unwrap();
        assert_eq!(rational.degree(), 1);
        let quadratic = learn(&[(-3, 2), (0, 1), (3, 2), (6, 5)]).unwrap();
        assert_eq!(quadratic.coefficients(), [1, 0, 9, 9]);
        assert_eq!(quadratic.evaluate(1), Ok((10, 9)));
        let negative = learn(&[(-2, -4), (0, 0), (3, -9), (6, -36)]).unwrap();
        assert_eq!(negative.coefficients(), [-1, 0, 0, 1]);
    }
    #[test]
    fn insufficient_contradictory_and_overflow_states_are_explicit() {
        assert_eq!(
            learn(&[(0, 0), (1, 1), (2, 4), (2, 4)]),
            Err(Error::Insufficient)
        );
        assert_eq!(
            learn(&[(0, 0), (1, 1), (2, 8), (3, 27)]),
            Err(Error::Inconsistent)
        );
        assert_eq!(
            learn(&[(0, 0), (1, 1), (1, 9), (2, 4)]),
            Err(Error::Inconsistent)
        );
        let mut state = Learner::default();
        for x in 0..4 {
            state.push(x, x * x).unwrap();
        }
        let previous = state;
        assert_eq!(state.push(9, 80), Err(Error::Inconsistent));
        assert_eq!(state, previous);
        assert_eq!(state.push(i128::MAX, 2), Err(Error::Overflow));
        assert_eq!(state, previous);
        assert_eq!(
            state.infer().unwrap().evaluate(i128::MAX),
            Err(Error::Overflow)
        );
        let base = 9_007_199_254_740_993_i128;
        let rows = [base, base + 1, base + 2, base + 3].map(|x| (x, 2 * x + 17));
        let law = learn(&rows).unwrap();
        assert_eq!(law.coefficients(), [0, 2, 17, 1]);
        assert_eq!(law.evaluate(base + 9), Ok((2 * (base + 9) + 17, 1)));
        assert!(core::mem::size_of::<Learner>() <= 192);
    }
    #[test]
    fn acquired_laws_supply_an_exact_new_rational_composition() {
        let inner = learn(&[(0, 0), (2, 1), (4, 4), (6, 9)]).unwrap();
        let outer = learn(&[(0, 1), (1, 2), (2, 5), (3, 10)]).unwrap();
        let shifted = learn(&[(0, 1), (1, 2), (2, 3), (3, 4)]).unwrap();
        assert_eq!(inner.coefficients(), [1, 0, 0, 4]);
        assert_eq!(outer.coefficients(), [1, 0, 1, 1]);
        assert_eq!(inner.evaluate_rational(1, -2), Ok((1, 16)));
        assert_eq!(outer.evaluate_rational(1, 4), Ok((17, 16)));
        let vocabulary = [inner, outer, shifted];
        let mut search = CompositionSearch::new(&vocabulary).unwrap();
        assert_eq!(
            search.predict((1, 1)),
            Ok(CompositionPrediction::Insufficient)
        );
        // Independent integer oracle for all ordered programs on even inputs.
        // Each function is described here by its original observed formula.
        fn oracle(index: usize, n: i128, d: i128) -> (i128, i128) {
            match index {
                0 => (n * n, 4 * d * d),
                1 => (n * n + d * d, d * d),
                2 => (n + d, d),
                _ => unreachable!(),
            }
        }
        let observations = [(0, 1), (2, 2), (4, 17), (6, 82)];
        let mut direct = 7u8;
        let mut composed = search.evidence().composed_positions;
        for (step, (x, y)) in observations.into_iter().enumerate() {
            search.observe((x, 1), (y, 1)).unwrap();
            for i in 0..3 {
                let (n, d) = oracle(i, x, 1);
                if n != y * d {
                    direct &= !(1 << i);
                }
                for j in 0..3 {
                    let (p, q) = oracle(j, n, d);
                    if p != y * q {
                        composed &= !(1 << (8 * i + j));
                    }
                }
            }
            assert_eq!(
                search.evidence(),
                CompositionEvidence {
                    accepted_observations: (step + 1) as u64,
                    direct_positions: direct,
                    composed_positions: composed,
                }
            );
            if step == 0 {
                assert_eq!(search.predict((1, 1)), Ok(CompositionPrediction::Ambiguous));
            }
        }
        assert_eq!(search.evidence().direct_positions, 0);
        assert_eq!(search.evidence().composed_positions, 2);
        assert_eq!(learn(&observations), Err(Error::Inconsistent));
        for numerator in -9i128..=9 {
            for denominator in 1i128..=3 {
                let fourth_power = numerator.pow(4);
                let scale = 16 * denominator.pow(4);
                match search.predict((numerator, denominator)).unwrap() {
                    CompositionPrediction::Conditional {
                        numerator,
                        denominator,
                    } => {
                        assert!(denominator > 0);
                        assert_eq!(numerator * scale, denominator * (fourth_power + scale));
                    }
                    other => panic!("unexpected prediction: {other:?}"),
                }
            }
        }
        // The new target may contain an unsupplied term that was zero on
        // every earlier observation. A later actual counterexample eliminates
        // the remaining program rather than asserting generalization.
        search.observe((1, 1), (65, 16)).unwrap();
        assert_eq!(
            search.predict((3, 1)),
            Ok(CompositionPrediction::Contradicted)
        );
    }

    #[test]
    fn selected_programs_become_primitives_for_another_actual_target() {
        let inner = learn(&[(0, 0), (2, 1), (4, 4), (6, 9)]).unwrap();
        let outer = learn(&[(0, 1), (1, 2), (2, 5), (3, 10)]).unwrap();
        let shifted = learn(&[(0, 1), (1, 2), (2, 3), (3, 4)]).unwrap();
        let base = [inner, outer, shifted];
        let mut first = CompositionSearch::new(&base).unwrap();
        assert!(first.unique_program().is_none());
        first.observe((0, 1), (1, 1)).unwrap();
        assert!(first.unique_program().is_none());
        for (x, y) in [(2, 2), (4, 17), (6, 82)] {
            first.observe((x, 1), (y, 1)).unwrap();
        }
        let acquired = first.unique_program().unwrap();
        assert_eq!(acquired.steps(), &[inner, outer]);
        assert_eq!(acquired.evaluate_rational(1, 1), Ok((17, 16)));
        let previous = [
            acquired,
            CompositionProgram::from_law(outer),
            CompositionProgram::from_law(shifted),
        ];
        let mut second = CompositionSearch::from_programs(&previous).unwrap();
        // A new target has degree eight. Its coefficients were not provided
        // to the search; the earlier selected program is an actual primitive.
        for (x, y) in [(0, 2), (2, 5), (4, 290), (6, 6725)] {
            second.observe((x, 1), (y, 1)).unwrap();
        }
        assert_eq!(second.evidence().direct_positions, 0);
        assert_eq!(second.evidence().composed_positions, 2);
        let third_order = second.unique_program().unwrap();
        assert_eq!(third_order.steps(), &[inner, outer, outer]);
        assert_eq!(third_order.evaluate_rational(1, 2), Ok((131585, 65536)));
        for n in -5i128..=5 {
            for d in 1i128..=3 {
                let scale = 16 * d.pow(4);
                let numerator = (n.pow(4) + scale).pow(2) + scale.pow(2);
                let denominator = scale.pow(2);
                match second.predict((n, d)).unwrap() {
                    CompositionPrediction::Conditional {
                        numerator: p,
                        denominator: q,
                    } => {
                        assert!(q > 0);
                        assert_eq!(p * denominator, numerator * q);
                    }
                    result => panic!("unexpected prediction: {result:?}"),
                }
            }
        }
        second.observe((1, 2), (2, 1)).unwrap();
        assert!(second.unique_program().is_none());
        assert_eq!(
            second.predict((3, 2)),
            Ok(CompositionPrediction::Contradicted)
        );
        // Previously extracted program is immutable; the host must revoke its
        // current applicability when the actual counterexample appears.
        assert_eq!(third_order.evaluate_rational(1, 2), Ok((131585, 65536)));
    }

    #[test]
    fn composed_generations_enforce_eight_steps_and_keep_distinct_positions() {
        let twice = learn(&[(0, 0), (1, 2), (2, 4), (3, 6)]).unwrap();
        let base = [twice];
        let mut first = CompositionSearch::new(&base).unwrap();
        first.observe((1, 1), (4, 1)).unwrap();
        let two = first.unique_program().unwrap();
        assert_eq!(two.steps().len(), 2);
        let vocab2 = [two];
        let mut second = CompositionSearch::from_programs(&vocab2).unwrap();
        second.observe((1, 1), (16, 1)).unwrap();
        let four = second.unique_program().unwrap();
        assert_eq!(four.steps().len(), 4);
        let vocab4 = [four];
        let mut third = CompositionSearch::from_programs(&vocab4).unwrap();
        third.observe((1, 1), (256, 1)).unwrap();
        let eight = third.unique_program().unwrap();
        assert_eq!(eight.steps().len(), MAX_PROGRAM_STEPS);
        assert_eq!(eight.evaluate_rational(1, 3), Ok((256, 3)));
        assert_eq!(eight.followed_by(&two), Err(ProgramLengthError));
        let bounded_vocab = [eight, two];
        let mut bounded = CompositionSearch::from_programs(&bounded_vocab).unwrap();
        assert_eq!(bounded.evidence().direct_positions, 3);
        assert_eq!(bounded.evidence().composed_positions, 1 << 9);
        bounded.observe((1, 1), (256, 1)).unwrap();
        assert_eq!(bounded.unique_program(), Some(eight));
        assert_eq!(
            bounded.predict((3, 2)),
            Ok(CompositionPrediction::Conditional {
                numerator: 384,
                denominator: 1
            })
        );
        let prior = bounded.evidence();
        assert_eq!(
            bounded.observe((i128::MAX, 1), (0, 1)),
            Err(CompositionError::Arithmetic(Error::Overflow))
        );
        assert_eq!(bounded.evidence(), prior);
        let duplicate_vocab = [four, four];
        let mut duplicate = CompositionSearch::from_programs(&duplicate_vocab).unwrap();
        duplicate.observe((1, 1), (16, 1)).unwrap();
        assert_eq!(duplicate.evidence().direct_positions, 3);
        assert_eq!(duplicate.evidence().composed_positions, 0);
        assert!(duplicate.unique_program().is_none());
        assert_eq!(
            duplicate.predict((3, 2)),
            Ok(CompositionPrediction::Conditional {
                numerator: 24,
                denominator: 1
            })
        );
    }

    #[test]
    fn composition_limits_and_arithmetic_refusals_preserve_exact_state() {
        let identity = learn(&[(0, 0), (1, 1), (2, 2), (3, 3)]).unwrap();
        let square = learn(&[(0, 0), (1, 1), (2, 4), (3, 9)]).unwrap();
        assert!(matches!(
            CompositionSearch::new(&[]),
            Err(CompositionError::InvalidVocabularySize)
        ));
        assert!(matches!(
            CompositionSearch::new(&[identity; 9]),
            Err(CompositionError::InvalidVocabularySize)
        ));
        let duplicates = [identity; 8];
        let mut search = CompositionSearch::new(&duplicates).unwrap();
        assert_eq!(search.evidence().direct_positions, u8::MAX);
        assert_eq!(search.evidence().composed_positions, u64::MAX);
        search.observe((6, -4), (-3, 2)).unwrap();
        assert_eq!(
            search.predict((3, 9)),
            Ok(CompositionPrediction::Conditional {
                numerator: 1,
                denominator: 3
            })
        );
        assert_eq!(search.evidence().direct_positions, u8::MAX);
        assert_eq!(search.evidence().composed_positions, u64::MAX);
        let vocabulary = [square];
        let mut bounded = CompositionSearch::new(&vocabulary).unwrap();
        bounded.observe((0, 1), (0, 1)).unwrap();
        let before = bounded.evidence();
        assert_eq!(
            bounded.observe((i128::MAX, 1), (2, 1)),
            Err(CompositionError::Arithmetic(Error::Overflow))
        );
        assert_eq!(bounded.evidence(), before);
        assert_eq!(
            bounded.observe((1, 0), (1, 1)),
            Err(CompositionError::Arithmetic(Error::Underdetermined))
        );
        assert_eq!(bounded.evidence(), before);
        assert_eq!(
            bounded.predict((i128::MAX, 1)),
            Err(CompositionError::Arithmetic(Error::Overflow))
        );
        assert_eq!(bounded.evidence(), before);
    }

    #[test]
    fn finite_grid_matches_independent_third_difference_and_minimum_degree() {
        for a in -5..=5 {
            for b in -5..=5 {
                for c in -5..=5 {
                    for d in -5..=5 {
                        let rows = [(0, a), (1, b), (2, c), (3, d)];
                        let result = learn(&rows);
                        let valid = d - 3 * c + 3 * b - a == 0;
                        assert_eq!(result.is_ok(), valid, "{rows:?}");
                        if let Ok(law) = result {
                            let degree = if c - 2 * b + a != 0 {
                                2
                            } else if b - a != 0 {
                                1
                            } else {
                                0
                            };
                            assert_eq!(law.degree(), degree);
                            for (x, y) in rows {
                                assert!(law.matches(x, y).unwrap());
                            }
                            let p = 2 * a + 2 * (b - a) * 4 + (c - 2 * b + a) * 4 * 3;
                            let (n, q) = law.evaluate(4).unwrap();
                            assert_eq!(2 * n, p * q);
                        }
                    }
                }
            }
        }
    }
}
