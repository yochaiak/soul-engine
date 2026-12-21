//! A bounded, versioned host-authorized envelope around the existing seven-input
//! transfer profile. The host authenticates the authorization and stores its
//! generation durably; this mathematical core neither authenticates a user
//! nor creates permission. Transfer never carries observations or answer tables.
//! Predictions remain conditional on the selected family and current evidence.
use crate::transfer::{Engine, Profile, Refusal, BUDGET, LESSONS, ROWS, UNKNOWN};

pub const ENVELOPE_BYTES: usize = 44;
const HEADER: [u8; 8] = *b"SULK\x01\x00\x00\x00";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidAuthorization,
    Unauthorized,
    MalformedEnvelope,
    ProfileMismatch,
    StaleGeneration,
    ActiveTransfer,
    NoActiveTransfer,
    Kernel(Refusal),
}

impl From<Refusal> for Error {
    fn from(error: Refusal) -> Self {
        Self::Kernel(error)
    }
}

/// Origin of the selected hypothesis family, rather than the origin of a
/// fact about the current task. The authorization generation is host scoped.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FamilyOrigin {
    NoAcquiredProfile,
    LocalExperience,
    AuthorizedTransfer { generation: u64 },
}

/// A read-only explanation of the current mathematical prediction. Even
/// a determined value remains conditional on the selected family.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PredictionStatus {
    InvalidInput,
    ContradictedFamily,
    Underdetermined,
    Conditional(u8),
}

/// Exposes the origin, accepted observation count and exact equation rank.
/// `observed_in_current_task` describes the row identity only: the caller
/// owns the actual evidence, and this report never authenticates its value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PredictionInspection {
    pub origin: FamilyOrigin,
    pub observations: u8,
    pub observed_in_current_task: bool,
    pub consistent_rank: Option<u8>,
    pub status: PredictionStatus,
}

/// A mathematical certificate using only observations admitted by this
/// instance in its current task. A conditional witness XORs the feature rows
/// to the queried feature row and the observed outputs to its predicted bit.
/// A contradiction witness XORs the feature rows to zero and outputs to one.
/// The host must verify the actual observations and discard the certificate
/// on reset, revocation or task/scope change. No certificate is transferred.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PredictionEvidence {
    pub inspection: PredictionInspection,
    /// A deterministic nonempty mask of observed input IDs, when available.
    /// The certificate need not be a minimum-cardinality explanation.
    pub observed_support: Option<u128>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InquiryStatus {
    Ready,
    IncompleteLocalExperience,
    BudgetExhausted,
    ContradictedFamily,
}

/// Available unobserved input IDs, encoded as exact 128-bit sets. The masks
/// describe the currently selected family; the host must authorize and obtain
/// any actual observation independently. They carry no authenticated answers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InquiryOptions {
    pub origin: FamilyOrigin,
    pub status: InquiryStatus,
    pub remaining_observations: u8,
    /// Either result for one of these rows adds one independent equation.
    pub rank_increasing_rows: u128,
    /// Observing one on a zero-predicted row contradicts the family.
    pub predicted_zero_rows: u128,
    /// Observing zero on a one-predicted row contradicts the family.
    pub predicted_one_rows: u128,
}

/// At most eight independently selected, current, compatible instances may
/// participate in one host-authorized inquiry. No profiles are imported by it.
pub const MAX_INQUIRY_FAMILIES: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PortfolioInquiryError {
    InvalidSize,
    DifferentScope,
    DuplicateIdentity,
    DifferentCurrentEvidence,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PortfolioInquiryStatus {
    Ready,
    IncompleteLocalExperience,
    NoViableFamilies,
    BudgetExhausted,
}

/// Exact aggregate options among the supplied, still-consistent families.
/// All masks refer to unobserved rows. A host must independently bind the
/// references to the same actual task and validate their current authority.
/// Equal admitted observations alone cannot authenticate that task identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PortfolioInquiry {
    pub status: PortfolioInquiryStatus,
    pub viable_families: u8,
    pub selected_families: u8,
    pub remaining_observations: u8,
    /// One currently viable family gains an independent equation either way.
    pub rank_increasing_for_any: u128,
    /// Every currently viable family gains a row, before any are excluded.
    pub rank_increasing_for_all: u128,
    pub falsifies_any_if_zero: u128,
    pub falsifies_any_if_one: u128,
    pub falsifies_all_if_zero: u128,
    pub falsifies_all_if_one: u128,
    /// The families include both fixed-zero and fixed-one predictions, so
    /// either independently observed output contradicts at least one family.
    pub distinguishes_either_answer: u128,
}

struct PortfolioContext {
    unseen: u128,
    viable_positions: u8,
    remaining: u8,
    status: PortfolioInquiryStatus,
}

fn portfolio_context(instances: &[&Instance]) -> Result<PortfolioContext, PortfolioInquiryError> {
    let first = instances
        .first()
        .ok_or(PortfolioInquiryError::InvalidSize)?;
    if instances.len() > MAX_INQUIRY_FAMILIES {
        return Err(PortfolioInquiryError::InvalidSize);
    }
    let unseen = first.kernel.unobserved_rows();
    for (index, instance) in instances.iter().enumerate() {
        if instance.scope != first.scope {
            return Err(PortfolioInquiryError::DifferentScope);
        }
        if instances[..index]
            .iter()
            .any(|previous| previous.identity == instance.identity)
        {
            return Err(PortfolioInquiryError::DuplicateIdentity);
        }
        if instance.kernel.unobserved_rows() != unseen
            || instance.observed_ones != first.observed_ones
        {
            return Err(PortfolioInquiryError::DifferentCurrentEvidence);
        }
    }
    let remaining = BUDGET - first.kernel.observation_count();
    let incomplete_experience = |instance: &Instance| {
        let count = instance.kernel.experience().count();
        count != 0 && count != LESSONS
    };
    let incomplete = instances
        .iter()
        .any(|instance| incomplete_experience(instance));
    let viable_positions = instances
        .iter()
        .enumerate()
        .filter(|(_, instance)| {
            !incomplete_experience(instance) && instance.kernel.ranks().next().is_some()
        })
        .fold(0u8, |positions, (index, _)| positions | (1u8 << index));
    let status = if incomplete {
        PortfolioInquiryStatus::IncompleteLocalExperience
    } else if viable_positions == 0 {
        PortfolioInquiryStatus::NoViableFamilies
    } else if remaining == 0 {
        PortfolioInquiryStatus::BudgetExhausted
    } else {
        PortfolioInquiryStatus::Ready
    };
    Ok(PortfolioContext {
        unseen,
        viable_positions,
        remaining,
        status,
    })
}

/// Combine exact single-family inquiry classifications without mutating the
/// learners or selecting an observation. Each caller-owned instance is
/// already independently opened under its own authority.
pub fn portfolio_inquiry(
    instances: &[&Instance],
) -> Result<PortfolioInquiry, PortfolioInquiryError> {
    let PortfolioContext {
        unseen,
        viable_positions,
        remaining,
        status,
    } = portfolio_context(instances)?;
    let mut report = PortfolioInquiry {
        status,
        viable_families: viable_positions.count_ones() as u8,
        selected_families: instances.len() as u8,
        remaining_observations: remaining,
        rank_increasing_for_any: 0,
        rank_increasing_for_all: 0,
        falsifies_any_if_zero: 0,
        falsifies_any_if_one: 0,
        falsifies_all_if_zero: 0,
        falsifies_all_if_one: 0,
        distinguishes_either_answer: 0,
    };
    if status != PortfolioInquiryStatus::Ready {
        return Ok(report);
    }
    report.rank_increasing_for_all = unseen;
    report.falsifies_all_if_zero = unseen;
    report.falsifies_all_if_one = unseen;
    for instance in instances
        .iter()
        .filter(|instance| instance.kernel.ranks().next().is_some())
    {
        let options = instance.inquiry_options();
        report.rank_increasing_for_any |= options.rank_increasing_rows;
        report.rank_increasing_for_all &= options.rank_increasing_rows;
        report.falsifies_any_if_zero |= options.predicted_one_rows;
        report.falsifies_any_if_one |= options.predicted_zero_rows;
        report.falsifies_all_if_zero &= options.predicted_one_rows;
        report.falsifies_all_if_one &= options.predicted_zero_rows;
    }
    report.distinguishes_either_answer = report.falsifies_any_if_zero & report.falsifies_any_if_one;
    Ok(report)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PortfolioObservationError {
    Portfolio(PortfolioInquiryError),
    InvalidInput,
    AlreadyObserved,
}

/// Exact potential effects of obtaining one currently unobserved Boolean
/// response. Bit i denotes the i-th supplied instance; identical mathematical
/// families in different instances remain separate labels, not probabilities.
/// Masks describe hypothetical branches and never authenticate an observation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PortfolioObservation {
    pub status: PortfolioInquiryStatus,
    pub input: u8,
    pub remaining_observations: u8,
    pub viable_positions: u8,
    /// Either independently observed outcome adds one equation to this family.
    pub rank_increasing: u8,
    pub fixed_zero: u8,
    pub fixed_one: u8,
}

impl PortfolioObservation {
    pub fn survives_if_zero(&self) -> u8 {
        self.rank_increasing | self.fixed_zero
    }

    pub fn survives_if_one(&self) -> u8 {
        self.rank_increasing | self.fixed_one
    }
}

/// Inspect a single proposed observation without scanning other inputs or
/// changing any instance. Scope, distinct identity and identical admitted
/// evidence are required just as for portfolio_inquiry. A host separately
/// authenticates current task and authority before obtaining the real answer.
/// Invalid and previously observed inputs are refused. Unavailable portfolios
/// return their status and viability metadata, with all actionable masks empty.
pub fn portfolio_observation_effect(
    instances: &[&Instance],
    input: u8,
) -> Result<PortfolioObservation, PortfolioObservationError> {
    let context = portfolio_context(instances).map_err(PortfolioObservationError::Portfolio)?;
    if input >= ROWS as u8 {
        return Err(PortfolioObservationError::InvalidInput);
    }
    if context.unseen & (1u128 << input) == 0 {
        return Err(PortfolioObservationError::AlreadyObserved);
    }
    let mut report = PortfolioObservation {
        status: context.status,
        input,
        remaining_observations: context.remaining,
        viable_positions: context.viable_positions,
        rank_increasing: 0,
        fixed_zero: 0,
        fixed_one: 0,
    };
    if report.status == PortfolioInquiryStatus::Ready {
        for (index, instance) in instances.iter().enumerate() {
            let position = 1u8 << index;
            if context.viable_positions & position == 0 {
                continue;
            }
            match instance.conditional_prediction(input) {
                Some(0) => report.fixed_zero |= position,
                Some(1) => report.fixed_one |= position,
                _ => report.rank_increasing |= position,
            }
        }
    }
    Ok(report)
}

/// A trusted host's explicit authorization for one source, recipient, scope,
/// generation and expected four-byte abstract profile. The host must verify
/// the actual grant before constructing this value; this is not a signature.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Permit {
    scope: u64,
    source: u64,
    recipient: u64,
    generation: u64,
    profile: Profile,
}

impl Permit {
    pub fn new(
        scope: u64,
        source: u64,
        recipient: u64,
        generation: u64,
        exact_profile: &[u8],
    ) -> Result<Self, Error> {
        if scope == 0 || source == 0 || recipient == 0 || source == recipient || generation == 0 {
            return Err(Error::InvalidAuthorization);
        }
        Ok(Self {
            scope,
            source,
            recipient,
            generation,
            profile: Profile::parse(exact_profile).map_err(|_| Error::InvalidAuthorization)?,
        })
    }

    pub fn generation(self) -> u64 {
        self.generation
    }

    /// Fixed little-endian, pointer-free wire format. No raw object layout,
    /// input, observation identity, answer or candidate coefficients are sent.
    fn envelope(self) -> [u8; ENVELOPE_BYTES] {
        let mut bytes = [0; ENVELOPE_BYTES];
        bytes[..8].copy_from_slice(&HEADER);
        bytes[8..16].copy_from_slice(&self.scope.to_le_bytes());
        bytes[16..24].copy_from_slice(&self.source.to_le_bytes());
        bytes[24..32].copy_from_slice(&self.recipient.to_le_bytes());
        bytes[32..40].copy_from_slice(&self.generation.to_le_bytes());
        bytes[40..].copy_from_slice(&self.profile.bytes());
        bytes
    }
}

/// A separate learner in one host-authorized scope. The high-water generation
/// is restored by the trusted host before opening a new instance, including
/// on restart. An in-memory permission cannot protect a rolled-back host store.
pub struct Instance {
    scope: u64,
    identity: u64,
    generation_floor: u64,
    active: Option<Permit>,
    kernel: Engine,
    // Needed only for an explicit current-task evidence request. Never part
    // of the transferable profile or persistent authorization envelope.
    observed_ones: u128,
}

impl Instance {
    pub fn new(scope: u64, identity: u64, generation_floor: u64) -> Result<Self, Error> {
        if scope == 0 || identity == 0 {
            return Err(Error::InvalidAuthorization);
        }
        Ok(Self {
            scope,
            identity,
            generation_floor,
            active: None,
            kernel: Engine::default(),
            observed_ones: 0,
        })
    }

    pub fn learn(&mut self, local_lesson: u128) -> Result<u8, Error> {
        Ok(self.kernel.learn(local_lesson)?)
    }

    pub fn local_profile(&self) -> Result<[u8; 4], Error> {
        Ok(self.kernel.experience().profile()?.bytes())
    }

    /// Export only an acquired local profile explicitly approved for the
    /// named recipient. Imported or current-task evidence is not exportable.
    pub fn export(&self, permit: Permit) -> Result<[u8; ENVELOPE_BYTES], Error> {
        if permit.scope != self.scope || permit.source != self.identity {
            return Err(Error::Unauthorized);
        }
        if self.local_profile()? != permit.profile.bytes() {
            return Err(Error::ProfileMismatch);
        }
        Ok(permit.envelope())
    }

    /// Import exactly the expected envelope under the explicit trusted grant.
    /// The actual kernel accepts only a fresh target session with complete or
    /// empty local training; any refused import leaves state unchanged.
    pub fn import(&mut self, permit: Permit, bytes: &[u8]) -> Result<(), Error> {
        if permit.scope != self.scope || permit.recipient != self.identity {
            return Err(Error::Unauthorized);
        }
        if self.active.is_some() {
            return Err(Error::ActiveTransfer);
        }
        if permit.generation <= self.generation_floor {
            return Err(Error::StaleGeneration);
        }
        if bytes.len() != ENVELOPE_BYTES || bytes[..8] != HEADER {
            return Err(Error::MalformedEnvelope);
        }
        if bytes != permit.envelope() {
            return Err(Error::Unauthorized);
        }
        self.kernel.import(&permit.profile.bytes())?;
        self.generation_floor = permit.generation;
        self.active = Some(permit);
        Ok(())
    }

    pub fn observe(&mut self, input: u8, output: u8) -> Result<(), Error> {
        self.kernel.observe(input, output)?;
        if output == 1 {
            self.observed_ones |= 1u128 << input;
        }
        Ok(())
    }

    /// This is a current, family-conditional prediction, never an independent
    /// observation or a verified fact about a new environment.
    pub fn conditional_prediction(&self, input: u8) -> Option<u8> {
        match self.kernel.predict(input) {
            UNKNOWN => None,
            value => Some(value),
        }
    }

    fn family_origin(&self) -> FamilyOrigin {
        match self.active {
            Some(permit) => FamilyOrigin::AuthorizedTransfer {
                generation: permit.generation(),
            },
            None if self.kernel.experience().count() == LESSONS => FamilyOrigin::LocalExperience,
            None => FamilyOrigin::NoAcquiredProfile,
        }
    }

    /// Inspect the same conditional inference without creating an observation,
    /// retaining additional state, or promoting a prediction to factual proof.
    pub fn inspect_prediction(&self, input: u8) -> PredictionInspection {
        let consistent_rank = self.kernel.ranks().next();
        let status = if input >= ROWS as u8 {
            PredictionStatus::InvalidInput
        } else if consistent_rank.is_none() {
            PredictionStatus::ContradictedFamily
        } else {
            match self.conditional_prediction(input) {
                Some(value) => PredictionStatus::Conditional(value),
                None => PredictionStatus::Underdetermined,
            }
        };
        PredictionInspection {
            origin: self.family_origin(),
            observations: self.kernel.observation_count(),
            observed_in_current_task: self.kernel.has_observed(input),
            consistent_rank,
            status,
        }
    }

    /// Explain an exact conditional result or the current family's failure
    /// without changing any observation, permission or selected family.
    /// Ordinary inference does not perform this bounded replay.
    pub fn inspect_prediction_evidence(&self, input: u8) -> PredictionEvidence {
        let inspection = self.inspect_prediction(input);
        let observed_support = match inspection.status {
            PredictionStatus::Conditional(_) | PredictionStatus::ContradictedFamily => {
                self.kernel.single_family_witness(input, self.observed_ones)
            }
            _ => None,
        };
        PredictionEvidence {
            inspection,
            observed_support,
        }
    }

    /// Classify the useful next observations in the current Boolean task.
    /// This single-family wrapper distinguishes information acquisition from
    /// independent tests that could falsify the family's conditional inference.
    /// Every ready mask is disjoint and their union is all unobserved inputs.
    /// When admission is unavailable or the family is contradicted, masks are
    /// empty. No observations, profile selection or permissions are modified.
    pub fn inquiry_options(&self) -> InquiryOptions {
        let remaining = BUDGET - self.kernel.observation_count();
        let trained = self.kernel.experience().count();
        let status = if trained != 0 && trained != LESSONS {
            InquiryStatus::IncompleteLocalExperience
        } else if remaining == 0 {
            InquiryStatus::BudgetExhausted
        } else if self.kernel.ranks().next().is_none() {
            InquiryStatus::ContradictedFamily
        } else {
            InquiryStatus::Ready
        };
        let mut options = InquiryOptions {
            origin: self.family_origin(),
            status,
            remaining_observations: remaining,
            rank_increasing_rows: 0,
            predicted_zero_rows: 0,
            predicted_one_rows: 0,
        };
        if status == InquiryStatus::Ready {
            let mut unseen = self.kernel.unobserved_rows();
            while unseen != 0 {
                let input = unseen.trailing_zeros() as u8;
                let bit = 1u128 << input;
                match self.conditional_prediction(input) {
                    Some(0) => options.predicted_zero_rows |= bit,
                    Some(1) => options.predicted_one_rows |= bit,
                    _ => options.rank_increasing_rows |= bit,
                }
                unseen &= unseen - 1;
            }
        }
        options
    }

    pub fn reset_current(&mut self) {
        self.kernel.reset();
        self.observed_ones = 0;
    }

    /// Revoke exactly the active grant, atomically forget target reductions
    /// and return to the recipient's own training (or cold state).
    /// The returned floor must be persisted by the authorized host.
    pub fn revoke(&mut self, permit: Permit) -> Result<u64, Error> {
        let active = self.active.ok_or(Error::NoActiveTransfer)?;
        if active != permit {
            return Err(Error::Unauthorized);
        }
        self.reset_current();
        self.kernel.restore()?;
        self.active = None;
        Ok(self.generation_floor)
    }

    pub fn active_generation(&self) -> Option<u64> {
        self.active.map(Permit::generation)
    }

    pub fn generation_floor(&self) -> u64 {
        self.generation_floor
    }
}
