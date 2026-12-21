//! An optional scalar host for scoped Engine instances in WebAssembly.
use soul_runtime::authorized_transfer::{
    Error, FamilyOrigin, Instance, Permit, PredictionStatus, ENVELOPE_BYTES,
};
use std::cell::RefCell;

#[derive(Default)]
struct State {
    learner: Option<Instance>,
    exported: Option<[u8; ENVELOPE_BYTES]>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

const OK: i32 = 0;
const INVALID_INPUT: i32 = -1;
const NOT_INITIALIZED: i32 = -2;
const ALREADY_INITIALIZED: i32 = -3;

fn status(error: Error) -> i32 {
    match error {
        Error::InvalidAuthorization => -4,
        Error::Unauthorized => -5,
        Error::MalformedEnvelope => -6,
        Error::ProfileMismatch => -7,
        Error::StaleGeneration => -8,
        Error::ActiveTransfer => -9,
        Error::NoActiveTransfer => -10,
        Error::Kernel(_) => -11,
    }
}

fn with_learner(apply: impl FnOnce(&mut Instance) -> i32) -> i32 {
    STATE.with(|state| {
        state
            .borrow_mut()
            .learner
            .as_mut()
            .map_or(NOT_INITIALIZED, apply)
    })
}

#[no_mangle]
pub extern "C" fn abi_version() -> i32 {
    1
}

#[no_mangle]
pub extern "C" fn open(scope: u64, identity: u64, generation_floor: u64) -> i32 {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.learner.is_some() {
            return ALREADY_INITIALIZED;
        }
        match Instance::new(scope, identity, generation_floor) {
            Ok(learner) => {
                state.learner = Some(learner);
                OK
            }
            Err(error) => status(error),
        }
    })
}

#[no_mangle]
pub extern "C" fn learn(low: u64, high: u64) -> i32 {
    with_learner(|learner| {
        let lesson = u128::from(low) | (u128::from(high) << 64);
        learner.learn(lesson).map_or_else(status, i32::from)
    })
}

#[no_mangle]
pub extern "C" fn local_profile() -> i32 {
    with_learner(|learner| {
        learner
            .local_profile()
            .map_or_else(status, i32::from_le_bytes)
    })
}

#[no_mangle]
pub extern "C" fn observe(row: u32, bit: u32) -> i32 {
    if row > 127 || bit > 1 {
        return INVALID_INPUT;
    }
    with_learner(|learner| {
        learner
            .observe(row as u8, bit as u8)
            .map_or_else(status, |_| OK)
    })
}

#[no_mangle]
pub extern "C" fn inspect(row: u32) -> i32 {
    if row > 127 {
        return INVALID_INPUT;
    }
    with_learner(|learner| {
        let report = learner.inspect_prediction(row as u8);
        let result = match report.status {
            PredictionStatus::Conditional(bit) => i32::from(bit),
            PredictionStatus::Underdetermined => 2,
            PredictionStatus::ContradictedFamily => 3,
            PredictionStatus::InvalidInput => return INVALID_INPUT,
        };
        let origin = match report.origin {
            FamilyOrigin::NoAcquiredProfile => 0,
            FamilyOrigin::LocalExperience => 1,
            FamilyOrigin::AuthorizedTransfer { .. } => 2,
        };
        result
            | (origin << 2)
            | (i32::from(report.observed_in_current_task) << 4)
            | (i32::from(report.observations) << 8)
            | (i32::from(report.consistent_rank.unwrap_or(u8::MAX)) << 16)
    })
}

#[no_mangle]
pub extern "C" fn generation_floor() -> u64 {
    STATE.with(|state| {
        state
            .borrow()
            .learner
            .as_ref()
            .map_or(0, Instance::generation_floor)
    })
}

#[no_mangle]
pub extern "C" fn reset_current() -> i32 {
    with_learner(|learner| {
        learner.reset_current();
        OK
    })
}

#[no_mangle]
pub extern "C" fn export_grant(
    scope: u64,
    source: u64,
    recipient: u64,
    generation: u64,
    profile: u32,
) -> i32 {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.exported = None;
        let Some(learner) = state.learner.as_ref() else {
            return NOT_INITIALIZED;
        };
        let result = Permit::new(scope, source, recipient, generation, &profile.to_le_bytes())
            .and_then(|permit| learner.export(permit));
        match result {
            Ok(bytes) => {
                state.exported = Some(bytes);
                OK
            }
            Err(error) => status(error),
        }
    })
}

#[no_mangle]
pub extern "C" fn exported_chunk(index: u32) -> u64 {
    STATE.with(|state| {
        let Some(exported) = state.borrow().exported else {
            return 0;
        };
        let mut word = [0; 8];
        match index {
            0..=4 => {
                let start = index as usize * word.len();
                word.copy_from_slice(&exported[start..start + 8]);
            }
            5 => word[..4].copy_from_slice(&exported[40..]),
            _ => return 0,
        }
        u64::from_le_bytes(word)
    })
}

#[no_mangle]
pub extern "C" fn import_grant(
    scope: u64,
    source: u64,
    recipient: u64,
    generation: u64,
    profile: u32,
    header: u64,
    wire_scope: u64,
    wire_source: u64,
    wire_recipient: u64,
    wire_generation: u64,
    wire_profile: u32,
) -> i32 {
    with_learner(|learner| {
        let mut bytes = [0; ENVELOPE_BYTES];
        for (chunk, word) in bytes[..40].chunks_exact_mut(8).zip([
            header,
            wire_scope,
            wire_source,
            wire_recipient,
            wire_generation,
        ]) {
            chunk.copy_from_slice(&word.to_le_bytes());
        }
        bytes[40..].copy_from_slice(&wire_profile.to_le_bytes());
        Permit::new(scope, source, recipient, generation, &profile.to_le_bytes())
            .and_then(|permit| learner.import(permit, &bytes))
            .map_or_else(status, |_| OK)
    })
}

#[no_mangle]
pub extern "C" fn revoke(
    scope: u64,
    source: u64,
    recipient: u64,
    generation: u64,
    profile: u32,
) -> i32 {
    with_learner(|learner| {
        Permit::new(scope, source, recipient, generation, &profile.to_le_bytes())
            .and_then(|permit| learner.revoke(permit))
            .map_or_else(status, |_| OK)
    })
}
