//! Optional scalar WebAssembly adapter for one current projective program.
use soul_runtime::polynomial::{
    ProjectiveError, ProjectiveLearner, ProjectiveProgram, ProjectiveSegment, ProjectiveSegmentPlan,
};
use std::cell::RefCell;

const OK: u32 = 0;
const INVALID_COORDINATE: u32 = 1;
const INSUFFICIENT: u32 = 2;
const INCONSISTENT: u32 = 3;
const POLE: u32 = 4;
const OVERFLOW: u32 = 5;
const NO_PROGRAM: u32 = 6;
const TOO_MANY_STAGES: u32 = 7;
const INVALID_GRID: u32 = 8;
const NO_SUCH_POINT: u32 = 9;
const LITERAL_GRID: u32 = 10;

type Pair = (i128, i128);

#[derive(Default)]
struct State {
    learner: ProjectiveLearner,
    program: Option<ProjectiveProgram>,
    grid: Option<ProjectiveSegment>,
    certificate: Option<ProjectiveSegmentPlan>,
    selected: Option<Pair>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn with_state<T>(apply: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|state| apply(&mut state.borrow_mut()))
}

fn status(error: ProjectiveError) -> u32 {
    match error {
        ProjectiveError::InvalidCoordinate => INVALID_COORDINATE,
        ProjectiveError::Insufficient => INSUFFICIENT,
        ProjectiveError::Inconsistent => INCONSISTENT,
        ProjectiveError::Pole => POLE,
        ProjectiveError::Overflow => OVERFLOW,
    }
}

impl State {
    fn clear_selection(&mut self) {
        self.grid = None;
        self.certificate = None;
        self.selected = None;
    }

    fn record(&mut self, evaluation: Result<Pair, ProjectiveError>) -> u32 {
        match evaluation {
            Ok(pair) => {
                self.selected = Some(pair);
                OK
            }
            Err(error) => status(error),
        }
    }
}

#[no_mangle]
pub extern "C" fn reset() {
    with_state(|state| *state = State::default());
}

#[no_mangle]
pub extern "C" fn clear_observations() {
    with_state(|state| state.learner = ProjectiveLearner::default());
}

#[no_mangle]
pub extern "C" fn observe(input_n: i64, input_d: i64, output_n: i64, output_d: i64) -> u32 {
    with_state(|state| {
        state
            .learner
            .push(
                (i128::from(input_n), i128::from(input_d)),
                (i128::from(output_n), i128::from(output_d)),
            )
            .map_or_else(status, |_| OK)
    })
}

#[no_mangle]
pub extern "C" fn append_stage() -> u32 {
    with_state(|state| {
        let law = match state.learner.infer() {
            Ok(law) => law,
            Err(error) => return status(error),
        };
        let next = match state.program {
            Some(program) => match program.followed_by(law) {
                Ok(next) => next,
                Err(_) => return TOO_MANY_STAGES,
            },
            None => ProjectiveProgram::from_law(law),
        };
        state.clear_selection();
        state.learner = ProjectiveLearner::default();
        state.program = Some(next);
        OK
    })
}

#[no_mangle]
pub extern "C" fn set_grid(
    first_n: i64,
    first_d: i64,
    last_n: i64,
    last_d: i64,
    count: u32,
) -> u32 {
    with_state(|state| {
        state.clear_selection();
        let Some(program) = state.program else {
            return NO_PROGRAM;
        };
        let source = ProjectiveSegment::from_endpoints(
            (i128::from(first_n), i128::from(first_d)),
            (i128::from(last_n), i128::from(last_d)),
            count as usize,
        );
        let Ok(source) = source else {
            return INVALID_GRID;
        };
        state.grid = Some(source);
        state.certificate = ProjectiveSegmentPlan::compile(&program, source).ok();
        if state.certificate.is_some() {
            OK
        } else {
            LITERAL_GRID
        }
    })
}

#[no_mangle]
pub extern "C" fn evaluate_grid(index: u32) -> u32 {
    with_state(|state| {
        state.selected = None;
        let Some(program) = state.program else {
            return NO_PROGRAM;
        };
        let evaluation = match state.certificate {
            Some(certificate) => certificate.value_at(index as usize),
            None => state
                .grid
                .and_then(|grid| grid.point(index as usize))
                .map(|point| program.evaluate_rational(point.0, point.1)),
        };
        evaluation.map_or(NO_SUCH_POINT, |value| state.record(value))
    })
}

#[no_mangle]
pub extern "C" fn evaluate_point(numerator: i64, denominator: i64) -> u32 {
    with_state(|state| {
        state.selected = None;
        let Some(program) = state.program else {
            return NO_PROGRAM;
        };
        state.record(program.evaluate_rational(i128::from(numerator), i128::from(denominator)))
    })
}

// Values are only valid immediately after a successful evaluate call. A
// scalar limb interface avoids host pointers and preserves all signed bits.
#[no_mangle]
pub extern "C" fn result_limb(component: u32, high: u32) -> i64 {
    with_state(|state| {
        let Some(pair) = state.selected else { return 0 };
        let value = match component {
            0 => pair.0,
            1 => pair.1,
            _ => return 0,
        };
        match high {
            0 => value as i64,
            1 => (value >> 64) as i64,
            _ => 0,
        }
    })
}
