//! Conditional exact affine calibration and finite projective roster inquiry.
//! Numerical candidates and predicted codebooks confer no current evidence or
//! authority. A host establishes the actual calibration/roster scope separately.
use super::{add, adjugate, coordinate, gcd, mul, normalize_matrix, product, Fraction, ProjectiveError, ProjectiveLaw};

pub const MAX_PROJECTIVE_ROSTER_LAWS: usize = 8;
pub const MAX_PROJECTIVE_ROSTER_PROBES: usize = MAX_PROJECTIVE_ROSTER_LAWS * MAX_PROJECTIVE_ROSTER_LAWS + 1;
pub const MAX_PROJECTIVE_CALIBRATION_ASSIGNMENTS: usize = 2 * MAX_PROJECTIVE_ROSTER_LAWS;

type Pair = (i128, i128);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectiveRosterError {
    InvalidRosterSize,
    DuplicateLaw,
    InvalidGridSize,
    InvalidCalibration,
    ProbeCollision,
    NoVerifiedSeparator,
    WrongCoordinate,
    CandidateMismatch,
    Mathematical(ProjectiveError),
}

impl From<ProjectiveError> for ProjectiveRosterError {
    fn from(error: ProjectiveError) -> Self {
        Self::Mathematical(error)
    }
}

fn validate_roster(laws: &[ProjectiveLaw]) -> Result<(), ProjectiveRosterError> {
    if laws.is_empty() || laws.len() > MAX_PROJECTIVE_ROSTER_LAWS {
        return Err(ProjectiveRosterError::InvalidRosterSize);
    }
    for (index, law) in laws.iter().enumerate() {
        if laws[..index].contains(law) {
            return Err(ProjectiveRosterError::DuplicateLaw);
        }
    }
    Ok(())
}

/// A checked exact rational affine coordinate map, rather than a proof that
/// two actual environments share that coordinate map.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectiveAffineCalibration {
    matrix: [i128; 4],
}

impl ProjectiveAffineCalibration {
    pub fn from_rational_parts(scale: Pair, shift: Pair) -> Result<Self, ProjectiveRosterError> {
        let scale = coordinate(scale)?;
        let shift = coordinate(shift)?;
        if scale.n == 0 {
            return Err(ProjectiveRosterError::InvalidCalibration);
        }
        Ok(Self::from_fractions(scale, shift)?)
    }

    fn from_fractions(scale: Fraction, shift: Fraction) -> Result<Self, ProjectiveError> {
        if scale.n == 0 {
            return Err(ProjectiveError::Inconsistent);
        }
        let common = gcd(scale.d as u128, shift.d as u128) as i128;
        let matrix = normalize_matrix([
            mul(scale.n, shift.d / common)?,
            mul(shift.n, scale.d / common)?,
            0,
            mul(scale.d, shift.d / common)?,
        ])?;
        Ok(Self { matrix })
    }

    pub const fn coefficients(&self) -> [i128; 4] {
        self.matrix
    }

    fn apply_fraction(&self, input: Fraction) -> Result<Fraction, ProjectiveError> {
        ProjectiveLaw { coefficients: self.matrix }.evaluate_fraction(input)
    }

    pub fn evaluate_rational(&self, numerator: i128, denominator: i128) -> Result<Pair, ProjectiveError> {
        let result = self.apply_fraction(coordinate((numerator, denominator))?)?;
        Ok((result.n, result.d))
    }

    /// Return mathematical coefficients for T M T^-1, conditionally on T.
    /// This is not a sequential checked equivalence proof or an acquired law.
    pub fn conjugated_coefficients(&self, law: &ProjectiveLaw) -> Result<[i128; 4], ProjectiveError> {
        product(product(self.matrix, law.coefficients())?, adjugate(self.matrix)?)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectiveCalibrationStatus {
    NoMatch,
    Unique,
    Ambiguous,
    Unresolved,
    UnsupportedReference,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectiveCalibrationAssignment {
    pub source_position: u8,
    pub transform: ProjectiveAffineCalibration,
}

/// Known checked-compatible assignments and any positions whose comparison
/// exhausted arithmetic. Unresolved positions cannot prove a unique match.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectiveCalibrationInquiry {
    pub status: ProjectiveCalibrationStatus,
    pub matched_positions: u8,
    pub unresolved_positions: u8,
    assignments: [ProjectiveCalibrationAssignment; MAX_PROJECTIVE_CALIBRATION_ASSIGNMENTS],
    length: usize,
}

impl ProjectiveCalibrationInquiry {
    fn empty() -> Self {
        let identity = ProjectiveAffineCalibration { matrix: [1, 0, 0, 1] };
        Self {
            status: ProjectiveCalibrationStatus::NoMatch,
            matched_positions: 0,
            unresolved_positions: 0,
            assignments: [ProjectiveCalibrationAssignment { source_position: 0, transform: identity }; MAX_PROJECTIVE_CALIBRATION_ASSIGNMENTS],
            length: 0,
        }
    }

    pub fn assignments(&self) -> &[ProjectiveCalibrationAssignment] {
        &self.assignments[..self.length]
    }

    fn consider(&mut self, position: usize, donor: &ProjectiveLaw, reference: &ProjectiveLaw, scale: Fraction) {
        match calibration_for_scale(donor, reference, scale).and_then(|transform| {
            let expected = transform.conjugated_coefficients(donor)?;
            Ok((transform, expected == reference.coefficients()))
        }) {
            Ok((transform, true)) => {
                self.assignments[self.length] = ProjectiveCalibrationAssignment { source_position: position as u8, transform };
                self.length += 1;
                self.matched_positions |= 1u8 << position;
            }
            Ok((_, false)) => {}
            Err(_) => self.unresolved_positions |= 1u8 << position,
        }
    }
}

// offset = P - m*p = m*(d/c) - d'/c'. Avoid forming a raw signed
// determinant or trace-square invariant to establish compatibility.
fn calibration_for_scale(donor: &ProjectiveLaw, reference: &ProjectiveLaw, scale: Fraction) -> Result<ProjectiveAffineCalibration, ProjectiveError> {
    let [_, _, c, d] = donor.coefficients();
    let [_, _, target_c, target_d] = reference.coefficients();
    let shift = scale.product(Fraction::new(d, c)?)?.sum(Fraction::new(target_d, target_c)?, true)?;
    ProjectiveAffineCalibration::from_fractions(scale, shift)
}

fn noncentered_scale(source_trace: i128, target_trace: i128, source_c: i128, target_c: i128) -> Result<Fraction, ProjectiveError> {
    Ok(Fraction::new(target_trace, source_trace)?.product(Fraction::new(source_c, target_c)?)?)
}

// Residue k=(bc-ad)/c^2. Fraction arithmetic can decline overlarge
// intermediates, which is unresolved rather than a mismatch.
fn residue(law: &ProjectiveLaw) -> Result<Fraction, ProjectiveError> {
    let [a, b, c, d] = law.coefficients();
    let product = Fraction::new(a, c)?.product(Fraction::new(d, c)?)?;
    Ok(Fraction::new(b, c)?.sum(product, true)?)
}

fn centered_scale(donor: &ProjectiveLaw, reference: &ProjectiveLaw) -> Result<Option<Fraction>, ProjectiveError> {
    let source = residue(donor)?;
    let target = residue(reference)?;
    if source.n == 0 || target.n == 0 {
        return Err(ProjectiveError::Inconsistent);
    }
    if (source.n < 0) != (target.n < 0) {
        return Ok(None);
    }
    let ratio = target.product(Fraction::new(source.d, source.n)?)?;
    let numerator = ratio.n as u128;
    let denominator = ratio.d as u128;
    let root_n = numerator.isqrt();
    let root_d = denominator.isqrt();
    if root_n * root_n != numerator || root_d * root_d != denominator {
        return Ok(None);
    }
    Ok(Some(Fraction::new(root_n as i128, root_d as i128)?))
}

/// Check all possible rational affine calibrations for the supplied non-affine
/// reference. An affine reference alone is outside this finite search. A
/// centered reference may admit both signs, while noncentered matches admit
/// at most one transform per donor. No unknown arithmetic comparison is
/// eliminated in order to claim a unique calibration.
pub fn infer_projective_calibrations(donors: &[ProjectiveLaw], reference: &ProjectiveLaw) -> Result<ProjectiveCalibrationInquiry, ProjectiveRosterError> {
    validate_roster(donors)?;
    let mut inquiry = ProjectiveCalibrationInquiry::empty();
    let [target_a, _, target_c, target_d] = reference.coefficients();
    if target_c == 0 {
        inquiry.status = ProjectiveCalibrationStatus::UnsupportedReference;
        return Ok(inquiry);
    }
    let target_trace = add(target_a, target_d);
    let target_centered = target_trace == Ok(0);
    for (position, donor) in donors.iter().enumerate() {
        let [source_a, _, source_c, source_d] = donor.coefficients();
        if source_c == 0 {
            continue;
        }
        let source_trace = add(source_a, source_d);
        if (source_trace == Ok(0)) != target_centered {
            continue;
        }
        if target_centered {
            match centered_scale(donor, reference) {
                Ok(Some(scale)) => {
                    inquiry.consider(position, donor, reference, scale);
                    // The positive square root is representable and nonzero.
                    // Both signs are distinct possible rational calibrations.
                    match scale.scale(-1) {
                        Ok(negative) => inquiry.consider(position, donor, reference, negative),
                        Err(_) => inquiry.unresolved_positions |= 1u8 << position,
                    }
                }
                Ok(None) => {}
                Err(_) => inquiry.unresolved_positions |= 1u8 << position,
            }
        } else {
            match (source_trace, target_trace) {
                (Ok(t), Ok(target_t)) => match noncentered_scale(t, target_t, source_c, target_c) {
                    Ok(scale) => inquiry.consider(position, donor, reference, scale),
                    Err(_) => inquiry.unresolved_positions |= 1u8 << position,
                },
                _ => inquiry.unresolved_positions |= 1u8 << position,
            }
        }
    }
    inquiry.status = if inquiry.unresolved_positions != 0 {
        ProjectiveCalibrationStatus::Unresolved
    } else {
        match inquiry.length {
            0 => ProjectiveCalibrationStatus::NoMatch,
            1 => ProjectiveCalibrationStatus::Unique,
            _ => ProjectiveCalibrationStatus::Ambiguous,
        }
    };
    Ok(inquiry)
}

/// A finite donor inquiry with all candidate predictions at one verified
/// common checked coordinate. The predictions are not actual new observations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectiveDonorCodebook<'a> {
    donors: &'a [ProjectiveLaw],
    probe: Fraction,
    values: [Pair; MAX_PROJECTIVE_ROSTER_LAWS],
}

impl<'a> ProjectiveDonorCodebook<'a> {
    pub fn at(donors: &'a [ProjectiveLaw], probe: Pair) -> Result<Self, ProjectiveRosterError> {
        validate_roster(donors)?;
        Self::at_normalized(donors, coordinate(probe)?)
    }

    fn at_normalized(donors: &'a [ProjectiveLaw], probe: Fraction) -> Result<Self, ProjectiveRosterError> {
        let mut values = [(0, 1); MAX_PROJECTIVE_ROSTER_LAWS];
        for (position, law) in donors.iter().enumerate() {
            let result = law.evaluate_fraction(probe)?;
            let value = (result.n, result.d);
            if values[..position].contains(&value) {
                return Err(ProjectiveRosterError::ProbeCollision);
            }
            values[position] = value;
        }
        Ok(Self { donors, probe, values })
    }

    pub const fn probe(&self) -> Pair {
        (self.probe.n, self.probe.d)
    }

    pub fn predicted_values(&self) -> &[Pair] {
        &self.values[..self.donors.len()]
    }

    /// Transport a finite distinguishing probe with T and T(f_i(q)). This
    /// does not construct or verify every target candidate's checked evaluator.
    pub fn transport(&self, transform: ProjectiveAffineCalibration) -> Result<ProjectiveCalibratedCodebook<'a>, ProjectiveRosterError> {
        let probe = transform.apply_fraction(self.probe)?;
        let mut values = [(0, 1); MAX_PROJECTIVE_ROSTER_LAWS];
        for (position, &value) in self.predicted_values().iter().enumerate() {
            let result = transform.apply_fraction(coordinate(value)?)?;
            let value = (result.n, result.d);
            if values[..position].contains(&value) {
                return Err(ProjectiveRosterError::ProbeCollision);
            }
            values[position] = value;
        }
        Ok(ProjectiveCalibratedCodebook { donors: self.donors, transform, probe, values })
    }
}

/// Find any checked all-candidate separator in the caller-supplied finite
/// probe grid, in its order. Raw spellings of a normalized repeat are skipped.
/// Failure establishes no verified separator in this grid, not mathematical
/// nonexistence. The host separately authorizes any actual external contact.
pub fn find_projective_donor_codebook<'a>(donors: &'a [ProjectiveLaw], grid: &[Pair]) -> Result<ProjectiveDonorCodebook<'a>, ProjectiveRosterError> {
    validate_roster(donors)?;
    if grid.is_empty() || grid.len() > MAX_PROJECTIVE_ROSTER_PROBES {
        return Err(ProjectiveRosterError::InvalidGridSize);
    }
    let mut seen = [Fraction::integer(0); MAX_PROJECTIVE_ROSTER_PROBES];
    let mut count = 0;
    for &raw in grid {
        let Ok(probe) = coordinate(raw) else { continue; };
        if seen[..count].contains(&probe) {
            continue;
        }
        seen[count] = probe;
        count += 1;
        if let Ok(codebook) = ProjectiveDonorCodebook::at_normalized(donors, probe) {
            return Ok(codebook);
        }
    }
    Err(ProjectiveRosterError::NoVerifiedSeparator)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectiveConditionalMatch {
    NoMatch,
    Candidate { source_position: u8 },
}

/// A checked single-law coefficient proposal, not a locally acquired law
/// or a transferable/current-evidence receipt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectiveCandidateProposal {
    pub source_position: u8,
    pub coefficients: [i128; 4],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectiveCalibratedCodebook<'a> {
    donors: &'a [ProjectiveLaw],
    transform: ProjectiveAffineCalibration,
    probe: Fraction,
    values: [Pair; MAX_PROJECTIVE_ROSTER_LAWS],
}

impl ProjectiveCalibratedCodebook<'_> {
    pub const fn probe(&self) -> Pair {
        (self.probe.n, self.probe.d)
    }

    pub fn predicted_values(&self) -> &[Pair] {
        &self.values[..self.donors.len()]
    }

    /// Compare a supplied actual finite response at this precise query. This
    /// is a conditional roster index, not a proved unrestricted current law.
    pub fn classify_observation(&self, actual_input: Pair, actual_output: Pair) -> Result<ProjectiveConditionalMatch, ProjectiveRosterError> {
        if coordinate(actual_input)? != self.probe {
            return Err(ProjectiveRosterError::WrongCoordinate);
        }
        let output = coordinate(actual_output)?;
        let value = (output.n, output.d);
        Ok(match self.predicted_values().iter().position(|&prediction| prediction == value) {
            Some(position) => ProjectiveConditionalMatch::Candidate { source_position: position as u8 },
            None => ProjectiveConditionalMatch::NoMatch,
        })
    }

    /// Only materialize the matching target candidate. Mathematical probe
    /// equivariance does not prove this candidate's checked dot products fit.
    /// Any checked refusal remains explicit and no support state is changed.
    pub fn checked_proposal(&self, actual_input: Pair, actual_output: Pair) -> Result<Option<ProjectiveCandidateProposal>, ProjectiveRosterError> {
        let ProjectiveConditionalMatch::Candidate { source_position } = self.classify_observation(actual_input, actual_output)? else {
            return Ok(None);
        };
        let coefficients = self.transform.conjugated_coefficients(&self.donors[source_position as usize])?;
        let predicted = ProjectiveLaw { coefficients }.evaluate_fraction(self.probe)?;
        if predicted != coordinate(actual_output)? {
            return Err(ProjectiveRosterError::CandidateMismatch);
        }
        Ok(Some(ProjectiveCandidateProposal { source_position, coefficients }))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectiveReflectionStatus {
    Trivial,
    Reflection(ProjectiveAffineCalibration),
    Unresolved,
    Unsupported,
}

/// The only possible nonidentity affine setwise stabilizer of a finite set
/// containing a non-affine projective law is reflection about the mean pole.
/// Prove/check that reflection exactly; unrepresentability remains unknown.
pub fn projective_roster_reflection(donors: &[ProjectiveLaw]) -> Result<ProjectiveReflectionStatus, ProjectiveRosterError> {
    validate_roster(donors)?;
    if donors.iter().all(|law| law.coefficients()[2] == 0) {
        return Ok(ProjectiveReflectionStatus::Unsupported);
    }
    Ok(checked_reflection(donors).unwrap_or(ProjectiveReflectionStatus::Unresolved))
}

fn checked_reflection(donors: &[ProjectiveLaw]) -> Result<ProjectiveReflectionStatus, ProjectiveError> {
    let mut sum = Fraction::integer(0);
    let mut count = 0;
    for law in donors {
        let [_, _, c, d] = law.coefficients();
        if c != 0 {
            sum = sum.sum(Fraction::new(d, c)?, true)?;
            count += 1;
        }
    }
    let shift = sum.divided_by(count)?.scale(2)?;
    let transform = ProjectiveAffineCalibration::from_fractions(Fraction::integer(-1), shift)?;
    for law in donors {
        let reflected = transform.conjugated_coefficients(law)?;
        if !donors.iter().any(|candidate| candidate.coefficients() == reflected) {
            return Ok(ProjectiveReflectionStatus::Trivial);
        }
    }
    Ok(ProjectiveReflectionStatus::Reflection(transform))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::polynomial::projective::ProjectiveLearner;

    fn learn(rows: [(Pair, Pair); 4]) -> ProjectiveLaw {
        let mut learner = ProjectiveLearner::default();
        for (input, output) in rows {
            learner.push(input, output).unwrap();
        }
        learner.infer().unwrap()
    }

    fn first() -> ProjectiveLaw {
        learn([((0,1),(1,2)),((1,1),(0,1)),((3,1),(2,1)),((4,1),(3,2))])
    }
    fn second() -> ProjectiveLaw {
        learn([((0,1),(1,1)),((2,1),(5,1)),((3,1),(4,1)),((4,1),(11,3))])
    }
    fn third() -> ProjectiveLaw {
        learn([((-1,1),(0,1)),((0,1),(1,1)),((1,1),(4,3)),((2,1),(3,2))])
    }
    fn reciprocal() -> ProjectiveLaw {
        learn([((1,1),(1,1)),((2,1),(1,2)),((3,1),(1,3)),((4,1),(1,4))])
    }
    fn negative_reciprocal() -> ProjectiveLaw {
        learn([((1,1),(-1,1)),((2,1),(-1,2)),((3,1),(-1,3)),((4,1),(-1,4))])
    }

    #[test]
    fn actual_independent_references_transport_the_same_donor_dictionary() {
        let laws = [first(),second(),third()];
        let reference_a = learn([((3,1),(4,1)),((5,1),(3,1)),((9,1),(7,1)),((11,1),(6,1))]);
        let reference_b = learn([((1,1),(-1,1)),((-3,1),(-9,1)),((-5,1),(-7,1)),((-7,1),(-19,3))]);
        let a = infer_projective_calibrations(&laws,&reference_a).unwrap();
        let b = infer_projective_calibrations(&laws,&reference_b).unwrap();
        assert_eq!(a.status,ProjectiveCalibrationStatus::Unique);
        assert_eq!(b.status,ProjectiveCalibrationStatus::Unique);
        assert_eq!((a.matched_positions,b.matched_positions),(1,2));
        assert_eq!(a.assignments()[0].transform.coefficients(),[2,3,0,1]);
        assert_eq!(b.assignments()[0].transform.coefficients(),[2,-1,0,-1]);
        assert_eq!(ProjectiveDonorCodebook::at(&laws,(0,1)),Err(ProjectiveRosterError::ProbeCollision));
        assert_eq!(ProjectiveDonorCodebook::at(&laws,(2,1)),Err(ProjectiveRosterError::Mathematical(ProjectiveError::Pole)));
        let donor = find_projective_donor_codebook(&laws,&[(0,1),(0,-1),(2,1),(5,1)]).unwrap();
        assert_eq!(donor.probe(),(5,1));
        assert_eq!(donor.predicted_values(),&[(4,3),(7,2),(12,7)]);
        let target_a = donor.transport(a.assignments()[0].transform).unwrap();
        let target_b = donor.transport(b.assignments()[0].transform).unwrap();
        assert_eq!(target_a.probe(),(13,1));
        assert_eq!(target_a.predicted_values(),&[(17,3),(10,1),(45,7)]);
        assert_eq!(target_b.probe(),(-9,1));
        assert_eq!(target_b.predicted_values(),&[(-5,3),(-6,1),(-17,7)]);
        assert_eq!(target_a.classify_observation((26,2),(30,3)),Ok(ProjectiveConditionalMatch::Candidate{source_position:1}));
        assert_eq!(target_a.classify_observation((14,1),(10,1)),Err(ProjectiveRosterError::WrongCoordinate));
        assert_eq!(target_a.checked_proposal((13,1),(999,1)),Ok(None));
        assert_eq!(target_a.checked_proposal((13,1),(10,1)),Ok(Some(ProjectiveCandidateProposal{source_position:1,coefficients:[9,-37,1,-5]})));
        assert_eq!(target_b.classify_observation((-9,1),(-17,7)),Ok(ProjectiveConditionalMatch::Candidate{source_position:2}));
    }

    #[test]
    fn centered_rational_square_and_reflection_ambiguity_are_explicit() {
        let r=reciprocal();
        let twice=learn([((1,1),(2,1)),((2,1),(1,1)),((3,1),(2,3)),((4,1),(1,2))]);
        let four=learn([((1,1),(4,1)),((2,1),(2,1)),((3,1),(4,3)),((4,1),(1,1))]);
        let negative=negative_reciprocal();
        let centered=infer_projective_calibrations(&[r,twice,negative],&r).unwrap();
        assert_eq!(centered.status,ProjectiveCalibrationStatus::Ambiguous);
        assert_eq!(centered.matched_positions,1);
        assert_eq!(centered.unresolved_positions,0);
        assert_eq!(centered.assignments().len(),2);
        assert_eq!(centered.assignments()[0].transform.coefficients(),[1,0,0,1]);
        assert_eq!(centered.assignments()[1].transform.coefficients(),[1,0,0,-1]);
        let square=infer_projective_calibrations(&[r],&four).unwrap();
        assert_eq!(square.status,ProjectiveCalibrationStatus::Ambiguous);
        assert_eq!(square.assignments()[0].transform.coefficients(),[2,0,0,1]);
        assert_eq!(square.assignments()[1].transform.coefficients(),[2,0,0,-1]);
        let f=first();
        let reflected=learn([((-1,1),(0,1)),((0,1),(-1,2)),((1,1),(-2,3)),((2,1),(-3,4))]);
        let pair=[f,reflected];
        let reflection=ProjectiveAffineCalibration::from_rational_parts((-1,1),(0,1)).unwrap();
        let ambiguous=infer_projective_calibrations(&pair,&f).unwrap();
        assert_eq!(ambiguous.status,ProjectiveCalibrationStatus::Ambiguous);
        assert_eq!(ambiguous.matched_positions,3);
        assert_eq!(projective_roster_reflection(&pair),Ok(ProjectiveReflectionStatus::Reflection(reflection)));
        assert_eq!(projective_roster_reflection(&[f,reflected,second()]),Ok(ProjectiveReflectionStatus::Trivial));
    }

    #[test]
    fn checked_selected_proposal_can_refuse_a_valid_equivariant_signature() {
        let laws=[reciprocal(),negative_reciprocal()];
        let scale=ProjectiveAffineCalibration::from_rational_parts((2,1),(0,1)).unwrap();
        let d=i128::MAX/2;
        let source=ProjectiveDonorCodebook::at(&laws,(1,d)).unwrap();
        assert_eq!(source.predicted_values(),&[(d,1),(-d,1)]);
        let target=source.transport(scale).unwrap();
        assert_eq!(target.probe(),(2,d));
        assert_eq!(target.predicted_values(),&[(2*d,1),(-2*d,1)]);
        assert_eq!(target.classify_observation((2,d),(2*d,1)),Ok(ProjectiveConditionalMatch::Candidate{source_position:0}));
        assert_eq!(target.checked_proposal((2,d),(2*d,1)),Err(ProjectiveRosterError::Mathematical(ProjectiveError::Overflow)));
        let alternate=ProjectiveDonorCodebook::at(&laws,(1,1)).unwrap().transport(scale).unwrap();
        assert_eq!(alternate.checked_proposal((2,1),(2,1)),Ok(Some(ProjectiveCandidateProposal{source_position:0,coefficients:[0,4,1,0]})));
    }

    #[test]
    fn bounded_refusals_never_create_unique_calibration_or_verified_grid() {
        let reference=first();
        // Authored internal arithmetic-boundary diagnostic only. It does not
        // claim this extreme law was acquired by the public learner.
        let extreme=ProjectiveLaw{coefficients:[i128::MAX,1,1,i128::MAX]};
        let inquiry=infer_projective_calibrations(&[reference,extreme],&reference).unwrap();
        assert_eq!(inquiry.status,ProjectiveCalibrationStatus::Unresolved);
        assert_eq!(inquiry.matched_positions,1);
        assert_eq!(inquiry.unresolved_positions,2);
        let laws=[reference,third()];
        let grid=[(i128::MAX-3,1),(i128::MAX-5,1),(i128::MAX-7,1),(i128::MAX-9,1),(i128::MAX-11,1)];
        assert_eq!(find_projective_donor_codebook(&laws,&grid),Err(ProjectiveRosterError::NoVerifiedSeparator));
        assert_eq!(ProjectiveDonorCodebook::at(&[reference,reference],(5,1)),Err(ProjectiveRosterError::DuplicateLaw));
        assert_eq!(ProjectiveAffineCalibration::from_rational_parts((0,1),(1,1)),Err(ProjectiveRosterError::InvalidCalibration));
    }
}
