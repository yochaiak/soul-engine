//! Explicit host-authorized transfer of one abstract acquired projective law.
//! A permitted candidate never supplies current observations or factual authority.
use super::{coordinate, gcd, Fraction, ProjectiveError, ProjectiveLaw, ProjectiveLearner};

pub const PROJECTIVE_CANDIDATE_ENVELOPE_BYTES: usize = 104;
const HEADER: [u8; 8] = *b"SULP\x01\x00\x00\x00";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectiveTransferError {
    InvalidAuthorization,
    Unauthorized,
    MalformedEnvelope,
    CandidateMismatch,
    StaleGeneration,
    ActiveTransfer,
    NoActiveTransfer,
    CurrentEvidence,
    Mathematical(ProjectiveError),
}

impl From<ProjectiveError> for ProjectiveTransferError {
    fn from(error: ProjectiveError) -> Self {
        Self::Mathematical(error)
    }
}

// Two nonzero integer rows are rationally proportional precisely when
// these primitive unsigned magnitude ratios and relative signs agree.
// This proves invertibility without overflowing a determinant product.
fn row_key(a: i128, b: i128) -> Option<(u128, u128, bool)> {
    let divisor = gcd(a.unsigned_abs(), b.unsigned_abs());
    if divisor == 0 {
        return None;
    }
    Some((
        a.unsigned_abs() / divisor,
        b.unsigned_abs() / divisor,
        a != 0 && b != 0 && (a < 0) != (b < 0),
    ))
}

fn valid_candidate(matrix: [i128; 4]) -> bool {
    let [a, b, c, d] = matrix;
    let (Some(first), Some(second)) = (row_key(a, b), row_key(c, d)) else {
        return false;
    };
    first != second
        && matrix.iter().fold(0, |g, value| gcd(g, value.unsigned_abs())) == 1
        && (matrix.contains(&i128::MIN)
            || matrix.iter().find(|&&value| value != 0).is_some_and(|&value| value > 0))
}

/// The trusted host constructs this value only after authenticating the
/// grant for the exact derived coefficient payload and recipient. A derived
/// coefficient can itself be sensitive, so no grant is inferred from data
/// or from the ability to construct this mathematical value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectiveCandidatePermit {
    scope: u64,
    source: u64,
    recipient: u64,
    generation: u64,
    candidate: ProjectiveLaw,
}

impl ProjectiveCandidatePermit {
    pub fn new(
        scope: u64,
        source: u64,
        recipient: u64,
        generation: u64,
        coefficients: [i128; 4],
    ) -> Result<Self, ProjectiveTransferError> {
        if scope == 0 || source == 0 || recipient == 0 || source == recipient || generation == 0
            || !valid_candidate(coefficients)
        {
            return Err(ProjectiveTransferError::InvalidAuthorization);
        }
        Ok(Self {
            scope,
            source,
            recipient,
            generation,
            candidate: ProjectiveLaw { coefficients },
        })
    }

    fn envelope(self) -> [u8; PROJECTIVE_CANDIDATE_ENVELOPE_BYTES] {
        let mut bytes = [0; PROJECTIVE_CANDIDATE_ENVELOPE_BYTES];
        bytes[..8].copy_from_slice(&HEADER);
        for (index, value) in [self.scope, self.source, self.recipient, self.generation].into_iter().enumerate() {
            let start = 8 + 8 * index;
            bytes[start..start + 8].copy_from_slice(&value.to_le_bytes());
        }
        for (index, value) in self.candidate.coefficients().into_iter().enumerate() {
            let start = 40 + 16 * index;
            bytes[start..start + 16].copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectiveTransferOrigin {
    Local,
    AuthorizedCandidate { source: u64, generation: u64 },
}

/// Inspectable current mathematical support. The lower bound saturates at
/// four; it does not authenticate observations or claim full-source coverage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectiveTransferInspection {
    pub origin: ProjectiveTransferOrigin,
    pub distinct_input_lower_bound: u8,
    pub supported: bool,
    pub failure: Option<ProjectiveError>,
}

/// One host-authorized instance. Imported coefficients are only a hypothesis
/// until four distinct, independently admitted finite current observations
/// agree. A contradictory or unrepresentable observation blocks current
/// applicability. The host retains observations for the ordinary fresh
/// fallback if the candidate is withdrawn. No actual input or output is
/// included in an export envelope.
pub struct ProjectiveTransferInstance {
    scope: u64,
    identity: u64,
    generation_floor: u64,
    local: ProjectiveLearner,
    active: Option<ProjectiveCandidatePermit>,
    imported_inputs: [Fraction; 4],
    imported_distinct: usize,
    failure: Option<ProjectiveError>,
}

impl ProjectiveTransferInstance {
    /// The trusted host restores its persisted high-water generation before
    /// opening the instance, including after restart or pre-import revocation.
    pub fn new(scope: u64, identity: u64, generation_floor: u64) -> Result<Self, ProjectiveTransferError> {
        if scope == 0 || identity == 0 {
            return Err(ProjectiveTransferError::InvalidAuthorization);
        }
        Ok(Self {
            scope,
            identity,
            generation_floor,
            local: ProjectiveLearner::default(),
            active: None,
            imported_inputs: [Fraction::integer(0); 4],
            imported_distinct: 0,
            failure: None,
        })
    }

    pub fn export(
        &self,
        permit: ProjectiveCandidatePermit,
    ) -> Result<[u8; PROJECTIVE_CANDIDATE_ENVELOPE_BYTES], ProjectiveTransferError> {
        if permit.scope != self.scope || permit.source != self.identity {
            return Err(ProjectiveTransferError::Unauthorized);
        }
        if self.active.is_some() {
            return Err(ProjectiveTransferError::CurrentEvidence);
        }
        if let Some(error) = self.failure {
            return Err(error.into());
        }
        if self.local.infer()? != permit.candidate {
            return Err(ProjectiveTransferError::CandidateMismatch);
        }
        Ok(permit.envelope())
    }

    pub fn import(
        &mut self,
        permit: ProjectiveCandidatePermit,
        bytes: &[u8],
    ) -> Result<(), ProjectiveTransferError> {
        if permit.scope != self.scope || permit.recipient != self.identity {
            return Err(ProjectiveTransferError::Unauthorized);
        }
        if self.active.is_some() {
            return Err(ProjectiveTransferError::ActiveTransfer);
        }
        if permit.generation <= self.generation_floor {
            return Err(ProjectiveTransferError::StaleGeneration);
        }
        if bytes.len() != PROJECTIVE_CANDIDATE_ENVELOPE_BYTES || bytes[..8] != HEADER {
            return Err(ProjectiveTransferError::MalformedEnvelope);
        }
        if bytes != permit.envelope() {
            return Err(ProjectiveTransferError::Unauthorized);
        }
        if self.local != ProjectiveLearner::default() || self.failure.is_some() {
            return Err(ProjectiveTransferError::CurrentEvidence);
        }
        self.active = Some(permit);
        self.generation_floor = permit.generation;
        Ok(())
    }

    fn observe_imported(
        &mut self,
        candidate: ProjectiveLaw,
        input: (i128, i128),
        output: (i128, i128),
    ) -> Result<(), ProjectiveError> {
        let input = coordinate(input)?;
        let output = coordinate(output)?;
        candidate.verify_pair(input, output)?;
        if self.imported_distinct < self.imported_inputs.len()
            && !self.imported_inputs[..self.imported_distinct].contains(&input)
        {
            self.imported_inputs[self.imported_distinct] = input;
            self.imported_distinct += 1;
        }
        Ok(())
    }

    /// A malformed zero denominator is rejected without counting as an
    /// accepted observation. Checked exhaustion and mathematical
    /// inconsistency block any further current publication until reset.
    pub fn observe(
        &mut self,
        input: (i128, i128),
        output: (i128, i128),
    ) -> Result<(), ProjectiveTransferError> {
        if let Some(error) = self.failure {
            return Err(error.into());
        }
        // Reject malformed pairs atomically before trying either coordinate.
        if input.1 == 0 || output.1 == 0 {
            return Err(ProjectiveError::InvalidCoordinate.into());
        }
        let result = if let Some(permit) = self.active {
            self.observe_imported(permit.candidate, input, output)
        } else {
            self.local.push(input, output)
        };
        if let Err(error @ (ProjectiveError::Inconsistent | ProjectiveError::Overflow)) = result {
            self.failure = Some(error);
        }
        Ok(result?)
    }

    pub fn inspection(&self) -> ProjectiveTransferInspection {
        let (origin, support) = if let Some(permit) = self.active {
            (
                ProjectiveTransferOrigin::AuthorizedCandidate {
                    source: permit.source,
                    generation: permit.generation,
                },
                self.imported_distinct,
            )
        } else {
            let support = if self.local.supported { 4 } else { self.local.distinct };
            (ProjectiveTransferOrigin::Local, support)
        };
        ProjectiveTransferInspection {
            origin,
            distinct_input_lower_bound: support as u8,
            supported: self.failure.is_none() && support >= 4,
            failure: self.failure,
        }
    }

    pub fn evaluate_rational(
        &self,
        numerator: i128,
        denominator: i128,
    ) -> Result<(i128, i128), ProjectiveTransferError> {
        if let Some(error) = self.failure {
            return Err(error.into());
        }
        let law = if let Some(permit) = self.active {
            if self.imported_distinct < 4 {
                return Err(ProjectiveError::Insufficient.into());
            }
            permit.candidate
        } else {
            self.local.infer()?
        };
        Ok(law.evaluate_rational(numerator, denominator)?)
    }

    /// Start a fresh current task. A still-host-authorized imported candidate
    /// remains a prior only; all earlier target support is discarded.
    pub fn reset_current(&mut self) {
        self.local = ProjectiveLearner::default();
        self.imported_inputs = [Fraction::integer(0); 4];
        self.imported_distinct = 0;
        self.failure = None;
    }

    /// Withdraw the exact active permit, remove all dependent current
    /// support and return the generation the host must persist. This cannot
    /// revoke copied bytes or a rolled-back host authorization store.
    pub fn revoke(
        &mut self,
        permit: ProjectiveCandidatePermit,
    ) -> Result<u64, ProjectiveTransferError> {
        let active = self.active.ok_or(ProjectiveTransferError::NoActiveTransfer)?;
        if active != permit {
            return Err(ProjectiveTransferError::Unauthorized);
        }
        self.active = None;
        self.reset_current();
        Ok(self.generation_floor)
    }

    pub const fn generation_floor(&self) -> u64 {
        self.generation_floor
    }

    pub fn active_generation(&self) -> Option<u64> {
        self.active.map(|permit| permit.generation)
    }
}
