// SPDX-License-Identifier: AGPL-3.0-only
use soul_runtime::authorized_transfer::{Error, Instance, Permit, ENVELOPE_BYTES};
use std::{
    env, fs,
    io::{Read, Write},
    path::Path,
    process,
};

type HostResult<T> = Result<T, Box<dyn std::error::Error>>;

const SCOPE: u64 = 30;
const SOURCE: u64 = 10;
const RECIPIENT: u64 = 11;
const FIRST: u8 = 2;
const NEXT: u8 = 3;
const PROFILE: [u8; 4] = [1, 7, 9, 2];
const OBSERVATIONS: [u8; 16] = [0, 0, 1, 1, 2, 1, 4, 1, 8, 0, 16, 0, 32, 0, 64, 0];
const HEADER: &[u8] = b"SOUL-HOST/1";
const PAYLOAD_BYTES: usize = 2 + OBSERVATIONS.len() + ENVELOPE_BYTES;
const VERIFIED_ROWS: usize = 128;
const USAGE: &str = "usage: soul-scoped-host {start|stage|read|recover} STORE [MIN_REVOKED_THROUGH]\n       soul-scoped-host preview STORE MIN_REVOKED_THROUGH ROW [ROW ...]";

struct Record {
    revoked_through: u8,
    active: u8,
    observations: [u8; OBSERVATIONS.len()],
    envelope: [u8; ENVELOPE_BYTES],
}

impl Record {
    fn fixture(active: u8, revoked_through: u8) -> HostResult<Self> {
        Ok(Self {
            revoked_through,
            active,
            observations: OBSERVATIONS,
            envelope: fixture_envelope(active)?,
        })
    }

    fn read(path: &Path) -> HostResult<Self> {
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take((HEADER.len() + PAYLOAD_BYTES + 1) as u64)
            .read_to_end(&mut bytes)?;
        let payload = bytes
            .strip_prefix(HEADER)
            .filter(|payload| payload.len() == PAYLOAD_BYTES)
            .ok_or("invalid scoped host record version or length")?;
        let (grant, remainder) = payload.split_at(2);
        let (observations, envelope) = remainder.split_at(OBSERVATIONS.len());
        let record = Self {
            revoked_through: grant[0],
            active: grant[1],
            observations: observations.try_into()?,
            envelope: envelope.try_into()?,
        };
        if !matches!(
            (record.revoked_through, record.active),
            (0, FIRST) | (FIRST, NEXT)
        ) || record.observations != OBSERVATIONS
        {
            return Err("record disagrees with the trusted fixture grant or observations".into());
        }
        Ok(record)
    }

    fn write_new(&self, path: &Path) -> HostResult<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        file.write_all(HEADER)?;
        file.write_all(&[self.revoked_through, self.active])?;
        file.write_all(&self.observations)?;
        file.write_all(&self.envelope)?;
        file.sync_all()?;
        Ok(())
    }

    fn replay(&self) -> HostResult<(Instance, u128)> {
        let mut receiver = checked(
            "create scoped receiver",
            Instance::new(SCOPE, RECIPIENT, u64::from(self.revoked_through)),
        )?;
        if self.revoked_through == FIRST {
            match receiver.import(permit(FIRST)?, &fixture_envelope(FIRST)?) {
                Err(Error::StaleGeneration) => {}
                outcome => {
                    return Err(format!("expected stale grant refusal, got {outcome:?}").into())
                }
            }
        }
        checked(
            "import saved envelope",
            receiver.import(permit(self.active)?, &self.envelope),
        )?;
        for pair in self.observations.chunks_exact(2) {
            checked(
                "replay authorized observation",
                receiver.observe(pair[0], pair[1]),
            )?;
        }

        let mut answers = 0u128;
        for row in 0..VERIFIED_ROWS as u8 {
            let expected = ((row & 7).count_ones() % 2) as u8;
            match receiver.conditional_prediction(row) {
                Some(bit) if bit == expected => answers |= u128::from(bit) << row,
                _ => return Err(format!("prediction disagrees with fixture at row {row}").into()),
            }
        }
        Ok((receiver, answers))
    }
}

fn checked<T>(action: &str, result: Result<T, Error>) -> HostResult<T> {
    result.map_err(|error| format!("{action}: {error:?}").into())
}

fn permit(generation: u8) -> HostResult<Permit> {
    checked(
        "create trusted fixture permit",
        Permit::new(SCOPE, SOURCE, RECIPIENT, u64::from(generation), &PROFILE),
    )
}

fn fixture_envelope(generation: u8) -> HostResult<[u8; ENVELOPE_BYTES]> {
    let mut donor = checked("create donor", Instance::new(SCOPE, SOURCE, 0))?;
    for mask in [1u8, 2, 4, 8, 16, 32, 64, 3, 5] {
        let lesson = (0..128u8).fold(0u128, |bits, row| {
            bits | (u128::from((row & mask).count_ones() % 2) << row)
        });
        checked("learn synthetic lesson", donor.learn(lesson))?;
    }
    checked("export fixture envelope", donor.export(permit(generation)?))
}

fn show(record: &Record, answers: u128) {
    if record.revoked_through == FIRST {
        eprintln!(
            "Refused generation {FIRST} at floor {}",
            record.revoked_through
        );
    }
    println!("128 fixture predictions {answers:032x}");
}

fn decimal_byte(raw: &std::ffi::OsStr, error: &'static str) -> HostResult<u8> {
    let text = raw.to_str().ok_or(error)?;
    let value: u8 = text.parse().map_err(|_| error)?;
    if value.to_string() != text {
        return Err(error.into());
    }
    Ok(value)
}

fn approved_record(store: &Path, minimum_floor: u8) -> HostResult<Record> {
    let record = Record::read(&store.join("committed"))?;
    if record.revoked_through < minimum_floor {
        return Err("committed record predates the trusted revocation floor".into());
    }
    Ok(record)
}

fn preview(store: &Path, floor: u8, rows: &[u8]) -> HostResult<()> {
    let record = approved_record(store, floor)?;
    let (_, answers) = record.replay()?;
    let items: Vec<_> = rows
        .iter()
        .map(|&row| {
            let style = if (answers >> row) & 1 == 0 {
                "plain"
            } else {
                "contrast"
            };
            format!(r#"{{"row":{row},"style":"{style}"}}"#)
        })
        .collect();
    println!(
        r#"{{"format":"soul-host-preview/1","scope":{SCOPE},"activeGeneration":{},"revokedThrough":{},"verifiedRows":{VERIFIED_ROWS},"observationsReplayed":{},"retainedBytes":{},"items":[{}]}}"#,
        record.active,
        record.revoked_through,
        OBSERVATIONS.len() / 2,
        HEADER.len() + PAYLOAD_BYTES,
        items.join(",")
    );
    Ok(())
}

fn run(command: &str, store: &Path, minimum_floor: Option<u8>) -> HostResult<()> {
    let committed = store.join("committed");
    let staged = store.join("staged");
    match command {
        "start" => {
            fs::create_dir(store)?;
            let record = Record::fixture(FIRST, 0)?;
            let (_, answers) = record.replay()?;
            record.write_new(&committed)?;
            show(&record, answers);
        }
        "stage" => {
            let record = Record::read(&committed)?;
            if record.active != FIRST {
                return Err("generation was already replaced".into());
            }
            let (mut receiver, _) = record.replay()?;
            let floor = checked("revoke active generation", receiver.revoke(permit(FIRST)?))?;
            Record::fixture(NEXT, u8::try_from(floor)?)?.write_new(&staged)?;
            println!("Staged replacement. The committed record is still authoritative.");
        }
        "read" | "recover" => {
            let current = approved_record(store, minimum_floor.unwrap_or(0))?;
            let (_, current_answers) = current.replay()?;
            if command == "recover" && staged.try_exists()? {
                let pending = Record::read(&staged)?;
                if current.active != FIRST || pending.revoked_through != current.active {
                    return Err("staged record does not replace the committed generation".into());
                }
                let (_, answers) = pending.replay()?;
                // Publish authority, observations, and floor together using
                // same-directory replacement on a trusted local filesystem.
                fs::rename(&staged, &committed)?;
                show(&pending, answers);
            } else {
                show(&current, current_answers);
            }
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn run_args() -> HostResult<()> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    let [command, store, rest @ ..] = args.as_slice() else {
        return Err(USAGE.into());
    };
    let command = command.to_str().ok_or("command must be UTF-8")?;
    if command == "preview" {
        let [floor, rows @ ..] = rest else {
            return Err(USAGE.into());
        };
        if rows.is_empty() || rows.len() > VERIFIED_ROWS {
            return Err("preview needs between 1 and 128 rows".into());
        }
        let rows = rows
            .iter()
            .map(|row| {
                let invalid = "expected a canonical preview row from 0 to 127";
                let value = decimal_byte(row, invalid)?;
                if usize::from(value) >= VERIFIED_ROWS {
                    return Err(invalid.into());
                }
                Ok(value)
            })
            .collect::<HostResult<Vec<_>>>()?;
        return preview(
            Path::new(store),
            decimal_byte(floor, "invalid trusted revocation floor")?,
            &rows,
        );
    }
    let minimum_floor = match rest {
        [] => None,
        [floor] if matches!(command, "read" | "recover") => {
            Some(decimal_byte(floor, "invalid trusted revocation floor")?)
        }
        _ => return Err(USAGE.into()),
    };
    run(command, Path::new(store), minimum_floor)
}

fn main() {
    if let Err(error) = run_args() {
        eprintln!("{error}");
        process::exit(1);
    }
}
