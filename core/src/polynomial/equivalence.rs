//! Incidental proof of mathematical equivalence of two surviving programs.
use super::{
    CompositionError, CompositionEvidence, CompositionPrediction, CompositionPrefixPlan,
    CompositionProgram, CompositionSearch, Fraction, Law, ProgramLengthError, VOCABULARY_LIMIT,
};

const BUCKET_WORDS: usize = 8;
const BUCKETS: usize = BUCKET_WORDS * u64::BITS as usize;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompositionCandidate {
    Direct(usize),
    Composed { inner: usize, outer: usize },
}

/// Two exact executable definitions shown to be the same rational polynomial
/// by a sufficient lower bound on distinct accepted observations. This is a
/// mathematical identity between the definitions, independent of their
/// continued ability to explain an external target or to execute without
/// intermediate arithmetic refusal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompositionEquivalenceCertificate {
    left: CompositionProgram,
    right: CompositionProgram,
    positions: (CompositionCandidate, CompositionCandidate),
    distinct_lower: u16,
    proof_degree: u16,
    common_prefix_steps: usize,
    common_suffix_steps: usize,
}

impl CompositionEquivalenceCertificate {
    pub fn left(&self) -> &CompositionProgram {
        &self.left
    }
    pub fn right(&self) -> &CompositionProgram {
        &self.right
    }

    /// Positions in the original immutable vocabulary before any derived
    /// common composition. These identities remain independent.
    pub fn original_positions(&self) -> (CompositionCandidate, CompositionCandidate) {
        self.positions
    }

    pub fn proof_degree_upper_bound(&self) -> u16 {
        self.proof_degree
    }
    pub fn proof_distinct_lower_bound(&self) -> u16 {
        self.distinct_lower
    }

    /// The exact original sequence pair to which the distinctness proof
    /// applied. Common prefix and suffix composition history is inspectable
    /// in the complete retained executable programs.
    pub fn base_steps(&self) -> (&[Law], &[Law]) {
        let left = self.left.steps();
        let right = self.right.steps();
        (
            &left[self.common_prefix_steps..left.len() - self.common_suffix_steps],
            &right[self.common_prefix_steps..right.len() - self.common_suffix_steps],
        )
    }

    /// Universal polynomial equality is preserved by common composition.
    /// The resulting executable programs may still differ in overflow behavior.
    pub fn followed_by(&self, common: &CompositionProgram) -> Result<Self, ProgramLengthError> {
        Ok(Self {
            left: self.left.followed_by(common)?,
            right: self.right.followed_by(common)?,
            common_suffix_steps: self.common_suffix_steps + common.steps().len(),
            ..*self
        })
    }

    pub fn preceded_by(&self, common: &CompositionProgram) -> Result<Self, ProgramLengthError> {
        Ok(Self {
            left: common.followed_by(&self.left)?,
            right: common.followed_by(&self.right)?,
            common_prefix_steps: self.common_prefix_steps + common.steps().len(),
            ..*self
        })
    }
}

/// Optional ordinary exact structural learning during the same observations
/// already supplied to a composition search. Equal canonical rationals always
/// occupy the same bucket; collisions can only reduce the distinctness count.
/// No future input, target-family identity or extra arithmetic contact is used.
/// The host retains the original verified observations and source provenance
/// for independent review. The compact in-memory certificate is not an
/// externally verifiable serialized proof or an authorization token.
pub struct CompositionEquivalenceSearch<'a> {
    search: CompositionSearch<'a>,
    occupied: [u64; BUCKET_WORDS],
    distinct_lower: u16,
}

impl<'a> CompositionEquivalenceSearch<'a> {
    fn with_search(search: CompositionSearch<'a>) -> Self {
        Self {
            search,
            occupied: [0; BUCKET_WORDS],
            distinct_lower: 0,
        }
    }

    pub fn new(vocabulary: &'a [Law]) -> Result<Self, CompositionError> {
        Ok(Self::with_search(CompositionSearch::new(vocabulary)?))
    }

    pub fn from_programs(vocabulary: &'a [CompositionProgram]) -> Result<Self, CompositionError> {
        Ok(Self::with_search(CompositionSearch::from_programs(
            vocabulary,
        )?))
    }

    pub fn from_compiled(plan: &'a CompositionPrefixPlan<'a>) -> Result<Self, CompositionError> {
        Ok(Self::with_search(CompositionSearch::from_compiled(plan)?))
    }

    pub fn observe(
        &mut self,
        input: (i128, i128),
        output: (i128, i128),
    ) -> Result<(), CompositionError> {
        let input = Fraction::new(input.0, input.1)?;
        let expected = Fraction::new(output.0, output.1)?;
        self.search.observe_fraction(input, expected)?;
        // Record distinctness only after the whole current observation succeeds.
        let bucket = canonical_bucket(input);
        let word = &mut self.occupied[bucket / u64::BITS as usize];
        let bit = 1u64 << (bucket % u64::BITS as usize);
        if *word & bit == 0 {
            *word |= bit;
            self.distinct_lower += 1;
        }
        Ok(())
    }

    pub fn evidence(&self) -> CompositionEvidence {
        self.search.evidence()
    }

    pub fn distinct_observation_lower_bound(&self) -> u16 {
        self.distinct_lower
    }

    pub fn predict(&self, input: (i128, i128)) -> Result<CompositionPrediction, CompositionError> {
        self.search.predict(input)
    }

    pub fn unique_program(&self) -> Option<CompositionProgram> {
        self.search.unique_program()
    }

    fn surviving_program(&self, candidate: CompositionCandidate) -> Option<CompositionProgram> {
        let size = self.search.vocabulary.len();
        let evidence = self.search.evidence();
        match candidate {
            CompositionCandidate::Direct(index)
                if index < size && evidence.direct_positions & (1u8 << index) != 0 =>
            {
                Some(self.search.vocabulary.program(index))
            }
            CompositionCandidate::Composed { inner, outer }
                if inner < size
                    && outer < size
                    && evidence.composed_positions
                        & (1u64 << (VOCABULARY_LIMIT * inner + outer))
                        != 0 =>
            {
                self.search
                    .vocabulary
                    .program(inner)
                    .followed_by(&self.search.vocabulary.program(outer))
                    .ok()
            }
            _ => None,
        }
    }

    /// Each surviving candidate agreed with every accepted input/output pair.
    /// For two surviving rational polynomials of degree at most D, more than
    /// D distinct inputs with equal outputs proves their polynomial difference
    /// is zero. The occupied-bucket count is a rigorous lower bound on the
    /// number of accepted distinct inputs, even for adversarial collisions.
    pub fn certify(
        &self,
        left: CompositionCandidate,
        right: CompositionCandidate,
    ) -> Option<CompositionEquivalenceCertificate> {
        if left == right {
            return None;
        }
        let first = self.surviving_program(left)?;
        let second = self.surviving_program(right)?;
        let degree = first.degree_upper_bound().max(second.degree_upper_bound());
        if self.distinct_lower <= degree {
            return None;
        }
        Some(CompositionEquivalenceCertificate {
            left: first,
            right: second,
            positions: (left, right),
            distinct_lower: self.distinct_lower,
            proof_degree: degree,
            common_prefix_steps: 0,
            common_suffix_steps: 0,
        })
    }
}

fn canonical_bucket(input: Fraction) -> usize {
    let numerator = input.n as u128;
    let denominator = input.d as u128;
    let folded = (numerator as u64)
        ^ ((numerator >> 64) as u64).rotate_left(17)
        ^ (denominator as u64).rotate_left(31)
        ^ ((denominator >> 64) as u64).rotate_left(47);
    let mut mixed = folded.wrapping_add(0x9e3779b97f4a7c15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((mixed ^ (mixed >> 31)) & (BUCKETS as u64 - 1)) as usize
}
