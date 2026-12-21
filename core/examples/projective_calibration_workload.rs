// SPDX-License-Identifier: AGPL-3.0-only
//! Compare exact batch strategies when the current sensor grid may be edited.
use soul_runtime::polynomial::{
    ProjectiveError, ProjectiveLaw, ProjectiveLearner, ProjectivePlan, ProjectiveProgram,
    ProjectiveSegment, ProjectiveSegmentPlan,
};
use std::env;
use std::hint::black_box;
use std::mem::size_of;
use std::time::{Duration, Instant};

type Pair = (i128, i128);
type Value = Result<Pair, ProjectiveError>;

const REQUESTS: usize = 32;
const SCHEDULES: [&str; 5] = ["once", "repeat", "sparse", "revised", "fresh"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Literal,
    Compiled,
    Segment,
    Delta,
    SegmentDelta,
    FormulaDelta,
}

impl Mode {
    const ALL: [Self; 6] = [
        Self::Literal,
        Self::Compiled,
        Self::Segment,
        Self::Delta,
        Self::SegmentDelta,
        Self::FormulaDelta,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Literal => "literal",
            Self::Compiled => "compiled",
            Self::Segment => "segment",
            Self::Delta => "delta",
            Self::SegmentDelta => "segment-delta",
            Self::FormulaDelta => "formula-delta",
        }
    }

    fn keeps_rows(self) -> bool {
        matches!(self, Self::Delta | Self::SegmentDelta | Self::FormulaDelta)
    }

    fn uses_compiled(self) -> bool {
        matches!(self, Self::Compiled | Self::Delta | Self::SegmentDelta)
    }
}

fn learn_law(transform: impl Fn(i128) -> Pair) -> ProjectiveLaw {
    let mut learner = ProjectiveLearner::default();
    for x in [2, 3, 5, 7] {
        learner.push((x, 1), transform(x)).unwrap();
    }
    learner.infer().unwrap()
}

fn calibrate() -> ProjectiveProgram {
    let inverse_gain = learn_law(|x| (1, 2 * x));
    let inverse = learn_law(|x| (1, x));
    assert_eq!(inverse_gain.coefficients(), [0, 1, 2, 0]);
    assert_eq!(inverse.coefficients(), [0, 1, 1, 0]);
    ProjectiveProgram::from_law(inverse_gain)
        .followed_by(inverse)
        .unwrap()
}

fn inputs(size: usize, schedule: &str) -> Vec<Vec<Pair>> {
    let requests = if schedule == "once" { 1 } else { REQUESTS };
    (0..requests)
        .map(|request| {
            let shift = if schedule == "fresh" { request } else { 0 } as i128;
            let mut points: Vec<Pair> = (0..size)
                .map(|index| (index as i128 - size as i128 / 2 + shift, 3))
                .collect();
            // Every sparse correction preserves the original endpoints. The
            // corrected batch repeats once before the next source revision.
            if schedule == "sparse" && matches!(request % 8, 4 | 5) {
                points[size / 2 + 2] = if request / 8 % 2 == 0 {
                    (101 + request as i128 / 8, 3)
                } else {
                    (i128::MAX, 1)
                };
            }
            if schedule == "revised" && request != 0 {
                points[size / 2 + 2] = if request % 8 == 0 {
                    (i128::MAX - request as i128, 1)
                } else {
                    (101 + request as i128, 3)
                };
            }
            points
        })
        .collect()
}

// Independently derive the result for this two-law workload. The first
// operation is undefined at zero even though the composed formula is 2*x.
// Inputs use denominator 1 or 3, so normalize before checked multiplication.
fn formula((n, d): Pair) -> Value {
    if n == 0 {
        return Err(ProjectiveError::Pole);
    }
    let (n, d) = match d {
        1 => (n, 1),
        3 if n % 3 == 0 => (n / 3, 1),
        3 => (n, 3),
        _ => panic!("outside the frozen fixture"),
    };
    n.checked_mul(2)
        .map(|n| (n, d))
        .ok_or(ProjectiveError::Overflow)
}

#[derive(Default)]
struct Metrics {
    certified: usize,
    refused: usize,
    reused: usize,
    changed: usize,
    scan: Duration,
    proof: Duration,
    delta: Duration,
}

struct Receiver<'a> {
    mode: Mode,
    program: &'a ProjectiveProgram,
    compiled: Option<ProjectivePlan>,
    previous: Vec<Pair>,
    results: Vec<Value>,
    metrics: Metrics,
}

impl<'a> Receiver<'a> {
    fn new(mode: Mode, program: &'a ProjectiveProgram, size: usize) -> Self {
        Self {
            mode,
            program,
            compiled: mode
                .uses_compiled()
                .then(|| ProjectivePlan::compile(program).unwrap()),
            previous: Vec::with_capacity(if mode.keeps_rows() { size } else { 0 }),
            results: Vec::with_capacity(size),
            metrics: Metrics::default(),
        }
    }

    fn segment(&mut self, points: &[Pair]) -> bool {
        let start = Instant::now();
        let input = ProjectiveSegment::from_points(points);
        self.metrics.scan += start.elapsed();
        let start = Instant::now();
        let plan = input.and_then(|input| ProjectiveSegmentPlan::compile(self.program, input));
        self.metrics.proof += start.elapsed();
        if let Ok(plan) = plan {
            self.metrics.certified += 1;
            self.results.extend(plan.values());
            true
        } else {
            self.metrics.refused += 1;
            false
        }
    }

    fn evaluate(&mut self, points: &[Pair]) {
        if self.mode.keeps_rows() && !self.previous.is_empty() {
            // Current raw pairs are compared exactly. A changed interior is
            // always recomputed; matching endpoints never authorize reuse.
            let started = Instant::now();
            let mut changed = 0;
            if self.previous != points {
                for ((old, value), &current) in self
                    .previous
                    .iter_mut()
                    .zip(self.results.iter_mut())
                    .zip(points)
                {
                    if *old != current {
                        *value = match self.mode {
                            Mode::FormulaDelta => formula(current),
                            _ => self
                                .compiled
                                .as_ref()
                                .unwrap()
                                .evaluate_rational(current.0, current.1),
                        };
                        *old = current;
                        changed += 1;
                    }
                }
            }
            self.metrics.delta += started.elapsed();
            self.metrics.reused += points.len() - changed;
            self.metrics.changed += changed;
            return;
        }

        self.results.clear();
        let attempt_segment = matches!(self.mode, Mode::Segment | Mode::SegmentDelta);
        if !attempt_segment || !self.segment(points) {
            if let Some(plan) = &self.compiled {
                self.results
                    .extend(points.iter().map(|&(n, d)| plan.evaluate_rational(n, d)));
            } else if self.mode == Mode::FormulaDelta {
                self.results.extend(points.iter().copied().map(formula));
            } else {
                self.results.extend(
                    points
                        .iter()
                        .map(|&(n, d)| self.program.evaluate_rational(n, d)),
                );
            }
        }
        self.metrics.changed += points.len();
        if self.mode.keeps_rows() {
            self.previous.extend_from_slice(points);
        }
    }

    fn buffer_bytes(&self) -> usize {
        self.previous.capacity() * size_of::<Pair>() + self.results.capacity() * size_of::<Value>()
    }
}

fn run(
    mode: Mode,
    program: &ProjectiveProgram,
    requests: &[Vec<Pair>],
    expected: &[Vec<Value>],
    trial: usize,
    schedule: &str,
) {
    let points = requests[0].len();
    let started = Instant::now();
    let mut receiver = Receiver::new(mode, program, points);
    let setup = started.elapsed();
    let mut verification = Duration::ZERO;
    for (batch, expected) in requests.iter().zip(expected) {
        receiver.evaluate(black_box(batch));
        let start = Instant::now();
        assert_eq!(black_box(&receiver.results), expected);
        verification += start.elapsed();
    }
    let buffer = receiver.buffer_bytes();
    let metrics = std::mem::take(&mut receiver.metrics);
    let end = Instant::now();
    drop(receiver);
    let teardown = end.elapsed();
    let total = started.elapsed();
    assert_eq!(metrics.reused + metrics.changed, requests.len() * points);
    println!(
        concat!(
            "{{\"trial\":{},\"schedule\":\"{}\",\"mode\":\"{}\",\"points\":{},",
            "\"requests\":{},\"certified\":{},\"fallback\":{},\"reused_rows\":{},",
            "\"evaluated_rows\":{},\"setup_ns\":{},\"input_scan_ns\":{},\"proof_ns\":{},",
            "\"delta_check_and_compute_ns\":{},\"result_check_ns\":{},\"teardown_ns\":{},",
            "\"total_ns\":{},\"client_buffer_bytes\":{}}}"
        ),
        trial,
        schedule,
        mode.name(),
        points,
        requests.len(),
        metrics.certified,
        metrics.refused,
        metrics.reused,
        metrics.changed,
        setup.as_nanos(),
        metrics.scan.as_nanos(),
        metrics.proof.as_nanos(),
        metrics.delta.as_nanos(),
        verification.as_nanos(),
        teardown.as_nanos(),
        total.as_nanos(),
        buffer,
    );
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    assert!((3..=4).contains(&args.len()), "SIZE SCHEDULE TRIALS [MODE]");
    let size: usize = args[0].parse().expect("grid size");
    let schedule = args[1].as_str();
    let trials: usize = args[2].parse().expect("trial count");
    assert!(
        (8..=65_536).contains(&size) && SCHEDULES.contains(&schedule) && (1..=50).contains(&trials)
    );
    let selected = args.get(3).map(|mode| {
        Mode::ALL
            .into_iter()
            .find(|candidate| candidate.name() == mode)
            .expect("mode")
    });

    let start = Instant::now();
    let program = calibrate();
    let calibration = start.elapsed();
    let start = Instant::now();
    let requests = inputs(size, schedule);
    let input_preparation = start.elapsed();
    let revised = requests
        .windows(2)
        .filter(|pair| pair[0] != pair[1])
        .count();
    let expected: Vec<Vec<Value>> = requests
        .iter()
        .map(|batch| {
            batch
                .iter()
                .map(|&(n, d)| {
                    let independent = formula((n, d));
                    assert_eq!(program.evaluate_rational(n, d), independent);
                    independent
                })
                .collect()
        })
        .collect();
    let poles = expected
        .iter()
        .flatten()
        .filter(|&&value| value == Err(ProjectiveError::Pole))
        .count();
    let overflow = expected
        .iter()
        .flatten()
        .filter(|&&value| value == Err(ProjectiveError::Overflow))
        .count();

    println!(
        concat!(
            "{{\"fixture\":\"two-stage-v1\",\"schedule\":\"{}\",\"points\":{},\"requests\":{},",
            "\"changed_requests\":{},\"poles\":{},\"overflow\":{},\"calibration_ns\":{},",
            "\"input_preparation_ns\":{},\"shared_input_bytes\":{},\"grader_buffer_bytes\":{}}}"
        ),
        schedule,
        size,
        requests.len(),
        revised,
        poles,
        overflow,
        calibration.as_nanos(),
        input_preparation.as_nanos(),
        requests
            .iter()
            .map(|row| row.capacity() * size_of::<Pair>())
            .sum::<usize>(),
        expected
            .iter()
            .map(|row| row.capacity() * size_of::<Value>())
            .sum::<usize>(),
    );

    for trial in 0..trials {
        for index in 0..Mode::ALL.len() {
            let mode = Mode::ALL[(trial + index) % Mode::ALL.len()];
            if selected.is_none() || selected == Some(mode) {
                run(mode, &program, &requests, &expected, trial, schedule);
            }
        }
    }
}
