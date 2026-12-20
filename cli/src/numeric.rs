//! Small standalone client of the portable intrinsic-learning library.
use soul_runtime::{
    affine::Moments,
    polynomial::Learner,
    relations::{Discovery, Profile, MAX_COLUMNS},
};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufRead};

fn integer(text: &str) -> Result<i128, String> {
    let n = text
        .parse::<i128>()
        .map_err(|_| "expected an exact signed integer")?;
    if n.to_string() != text {
        return Err("expected a canonical signed integer".into());
    }
    Ok(n)
}

#[derive(Default)]
struct Column {
    present: u64,
    values: BTreeSet<String>,
}
fn relate() -> Result<(), String> {
    // This standalone adapter ingests two headerless TSV tables separated
    // by a line containing ---; values have exact string equality semantics.
    // The portable learner receives only profile counts and proof counts.
    let mut tables: [Vec<Column>; 2] = [Vec::new(), Vec::new()];
    let mut rows = [0u64; 2];
    let mut side = 0;
    let mut bytes = 0usize;
    for line in io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        bytes = bytes
            .checked_add(line.len().saturating_add(1))
            .ok_or("input too large")?;
        if bytes > 32 * 1024 * 1024 {
            return Err("input too large".into());
        }
        if line == "---" {
            if side != 0 || rows[0] == 0 {
                return Err("one table separator required".into());
            }
            side = 1;
            continue;
        }
        let fields: Vec<_> = line.split('\t').collect();
        if fields.is_empty() || fields.len() > MAX_COLUMNS {
            return Err("unsupported column count".into());
        }
        let table = &mut tables[side];
        if table.is_empty() {
            table.resize_with(fields.len(), Column::default);
        }
        if table.len() != fields.len() {
            return Err("inconsistent column count".into());
        }
        rows[side] += 1;
        for (column, value) in table.iter_mut().zip(fields) {
            if value.trim().is_empty() {
                continue;
            }
            column.present += 1;
            column.values.insert(value.to_owned());
        }
    }
    if side != 1 || rows[1] == 0 {
        return Err("two tables required".into());
    }
    let mut signatures = BTreeMap::new();
    let mut profile = |columns: &[Column]| {
        columns
            .iter()
            .map(|column| {
                let signature = (
                    column.values.first().cloned(),
                    column.values.last().cloned(),
                );
                let next = (signatures.len() + 1) as u16;
                Profile {
                    present: column.present,
                    distinct: column.values.len() as u64,
                    signature: *signatures.entry(signature).or_insert(next),
                }
            })
            .collect::<Vec<_>>()
    };
    let left = profile(&tables[0]);
    let right = profile(&tables[1]);
    let mut discovery = Discovery::new(&left, rows[0], &right, rows[1])
        .map_err(|e| format!("invalid profiles: {e:?}"))?;
    for i in 0..left.len() {
        for j in 0..right.len() {
            if discovery.pending() & (1 << (i * MAX_COLUMNS + j)) != 0 {
                let overlap = tables[0][i]
                    .values
                    .intersection(&tables[1][j].values)
                    .count() as u64;
                discovery
                    .observe(i, j, overlap)
                    .map_err(|e| format!("invalid proof: {e:?}"))?;
            }
        }
    }
    let (left_key, right_key) = discovery
        .infer()
        .map_err(|e| format!("no unique relation established: {e:?}"))?;
    println!(
        "column {} <-> column {} on {} rows ({} candidates checked)",
        left_key + 1,
        right_key + 1,
        rows[0],
        discovery.candidates().count_ones()
    );
    Ok(())
}

fn run() -> Result<(), String> {
    let mut arguments = std::env::args().skip(1);
    let operation = arguments.next();
    if operation.as_deref() == Some("relate") {
        if arguments.next().is_some() {
            return Err("relate requires two TSV tables on standard input".into());
        }
        return relate();
    }
    let discover = operation.as_deref() == Some("discover");
    if !discover && operation.as_deref() != Some("affine") {
        return Err(
            "Usage: soul-core affine|discover [integer ...] < observations (x y), or soul-core relate < two TSV tables separated by ---"
                .into(),
        );
    }
    let mut inputs = Vec::new();
    for argument in arguments {
        if inputs.len() == 8 {
            return Err("provide at most eight evaluation arguments".into());
        }
        inputs.push(integer(&argument)?);
    }

    // The observations stay in a fixed-size accumulator. A malformed or
    // over-budget observation stops the invocation before any law is shown.
    let mut moments = Moments::default();
    let mut learner = Learner::default();
    for line in io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let mut pair = line.split_whitespace();
        let (Some(x), Some(y), None) = (pair.next(), pair.next(), pair.next()) else {
            return Err("each observation must contain exactly two integers".into());
        };
        let (x, y) = (integer(x)?, integer(y)?);
        if discover {
            learner.push(x, y)
        } else {
            moments.push(x, y)
        }
        .map_err(|e| format!("observation refused: {e:?}"))?;
    }

    if discover {
        let law = learner
            .infer()
            .map_err(|e| format!("no exact relation established: {e:?}"))?;
        let [a, b, c, d] = law.coefficients();
        let values = inputs
            .iter()
            .map(|x| {
                law.evaluate(*x)
                    .map_err(|e| format!("evaluation refused: {e:?}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        println!("degree {}: y = ({a}*x*x + {b}*x + {c})/{d}", law.degree());
        for (x, (p, q)) in inputs.into_iter().zip(values) {
            println!("{x} -> {p}/{q}");
        }
        return Ok(());
    }
    let law = moments
        .infer()
        .map_err(|e| format!("no exact relation established: {e:?}"))?;
    let (a, b, d) = law.coefficients();
    let evaluations = inputs
        .iter()
        .map(|x| {
            law.evaluate(*x)
                .map_err(|e| format!("evaluation refused: {e:?}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    println!("y = ({a}*x + {b})/{d}");
    for (x, (p, q)) in inputs.into_iter().zip(evaluations) {
        println!("{x} -> {p}/{q}");
    }
    Ok(())
}

pub fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            std::process::ExitCode::FAILURE
        }
    }
}
