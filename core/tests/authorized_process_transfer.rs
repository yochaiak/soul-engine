use soul_runtime::authorized_transfer::{
    Error, FamilyOrigin, Instance, Permit, PredictionEvidence, ENVELOPE_BYTES,
};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::time::{SystemTime, UNIX_EPOCH};

const SCOPE: u64 = 30;
const SOURCE: u64 = 10;
const RECIPIENT: u64 = 11;
const FIRST: u64 = 2;
const NEXT: u64 = FIRST + 1;
const PROFILE: [u8; 4] = [1, 7, 9, 2];
const LOCAL: [u8; 4] = [1, 7, 9, 4];
const PHASE: &str = "SOUL_ENGINE_TEST_AUTHORIZED_PROCESS_PHASE";
const HISTORICAL: &str = "SOUL_ENGINE_TEST_AUTHORIZED_HISTORICAL_EXE";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let start = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let path = env::temp_dir().join(format!(
            "soul-authorized-transfer-{}-{}",
            process::id(),
            start.as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug, Eq, PartialEq)]
struct Snapshot {
    active: Option<u64>,
    floor: u64,
    local: Result<[u8; 4], Error>,
    evidence: [PredictionEvidence; 128],
}

fn snapshot(instance: &Instance) -> Snapshot {
    Snapshot {
        active: instance.active_generation(),
        floor: instance.generation_floor(),
        local: instance.local_profile(),
        evidence: std::array::from_fn(|input| instance.inspect_prediction_evidence(input as u8)),
    }
}

fn permit(generation: u64) -> Permit {
    Permit::new(SCOPE, SOURCE, RECIPIENT, generation, &PROFILE).unwrap()
}

fn lesson(prediction: impl Fn(u8) -> bool) -> u128 {
    (0..128).fold(0, |bits, row| bits | (u128::from(prediction(row)) << row))
}

fn local_recipient(floor: u64) -> Instance {
    let mut receiver = Instance::new(SCOPE, RECIPIENT, floor).unwrap();
    for term in [3, 5, 6, 9, 10, 12, 17, 18, 20] {
        receiver.learn(lesson(|row| row & term == term)).unwrap();
    }
    assert_eq!(receiver.local_profile(), Ok(LOCAL));
    receiver
}

fn export_fixtures(dir: &Path) {
    let mut donor = Instance::new(SCOPE, SOURCE, 0).unwrap();
    for mask in [1, 2, 4, 8, 16, 32, 64, 3, 5] {
        donor
            .learn(lesson(|row| (row & mask).count_ones() % 2 == 1))
            .unwrap();
    }
    assert_eq!(donor.local_profile(), Ok(PROFILE));
    for (name, generation) in [("first.sulk", FIRST), ("next.sulk", NEXT)] {
        fs::write(dir.join(name), donor.export(permit(generation)).unwrap()).unwrap();
    }
}

fn replay_and_verify(receiver: &mut Instance, generation: u64) {
    assert_eq!(receiver.active_generation(), Some(generation));
    assert_eq!(receiver.generation_floor(), generation);
    for row in 0..128 {
        let inspected = receiver.inspect_prediction(row);
        assert_eq!(
            inspected.origin,
            FamilyOrigin::AuthorizedTransfer { generation }
        );
        assert_eq!(inspected.observations, 0);
        assert_eq!(receiver.conditional_prediction(row), None);
    }

    receiver.observe(0, 0).unwrap();
    for bit in 0..7 {
        receiver.observe(1 << bit, u8::from(bit < 3)).unwrap();
    }
    for row in 0u8..128 {
        let answer = ((row & 7).count_ones() % 2) as u8;
        assert_eq!(
            receiver.conditional_prediction(row),
            Some(answer),
            "row {row}"
        );
    }
}

fn receive_and_revoke(dir: &Path) {
    let wire = fs::read(dir.join("first.sulk")).unwrap();
    let grant = permit(FIRST);
    for (scope, identity) in [(SCOPE + 1, RECIPIENT), (SCOPE, RECIPIENT + 1)] {
        let mut wrong = Instance::new(scope, identity, 0).unwrap();
        let before = snapshot(&wrong);
        assert_eq!(wrong.import(grant, &wire), Err(Error::Unauthorized));
        assert_eq!(snapshot(&wrong), before);
    }

    let mut receiver = local_recipient(0);
    let local = snapshot(&receiver);
    for (offset, value) in [(4, 2), (5, 1)] {
        let mut unsupported = wire.clone();
        unsupported[offset] = value;
        assert_eq!(
            receiver.import(grant, &unsupported),
            Err(Error::MalformedEnvelope)
        );
        assert_eq!(snapshot(&receiver), local);
    }
    receiver.import(grant, &wire).unwrap();
    replay_and_verify(&mut receiver, FIRST);
    let active = snapshot(&receiver);
    assert_eq!(receiver.import(grant, &wire), Err(Error::ActiveTransfer));
    assert_eq!(receiver.revoke(permit(NEXT)), Err(Error::Unauthorized));
    assert_eq!(snapshot(&receiver), active);

    let floor = receiver.revoke(grant).unwrap();
    assert_eq!(floor, FIRST);
    assert_eq!(snapshot(&receiver), Snapshot { floor, ..local });

    // The trusted test directory stores the revoked floor only. Neither
    // the active transfer nor the task observations cross the restart.
    let mut saved = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dir.join("generation-floor"))
        .unwrap();
    saved.write_all(&floor.to_le_bytes()).unwrap();
    saved.sync_all().unwrap();
}

fn recover_and_receive(dir: &Path) {
    let floor = u64::from_le_bytes(
        fs::read(dir.join("generation-floor"))
            .unwrap()
            .try_into()
            .unwrap(),
    );
    assert_eq!(floor, FIRST);
    let mut receiver = local_recipient(floor);
    let before = snapshot(&receiver);
    let old_wire = fs::read(dir.join("first.sulk")).unwrap();
    assert_eq!(
        receiver.import(permit(FIRST), &old_wire),
        Err(Error::StaleGeneration)
    );
    assert_eq!(snapshot(&receiver), before);

    let new_wire = fs::read(dir.join("next.sulk")).unwrap();
    receiver.import(permit(NEXT), &new_wire).unwrap();
    replay_and_verify(&mut receiver, NEXT);
}

fn run_process(executable: &Path, scratch: &Scratch, phase: &str) {
    let result = Command::new(executable)
        .args([
            "--exact",
            "scoped_transfer_survives_process_restart",
            "--nocapture",
        ])
        .env(PHASE, phase)
        .env_remove(HISTORICAL)
        .current_dir(&scratch.0)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{phase}: {}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}

fn verify_wire(dir: &Path, name: &str, generation: u64) {
    let wire: [u8; ENVELOPE_BYTES] = fs::read(dir.join(name)).unwrap().try_into().unwrap();
    // Explicit bytes from the fixture's portable wire contract, independent
    // of any native layout or production serialization helper.
    let fields = [
        *b"SULK\x01\0\0\0",
        [30, 0, 0, 0, 0, 0, 0, 0],
        [10, 0, 0, 0, 0, 0, 0, 0],
        [11, 0, 0, 0, 0, 0, 0, 0],
        [generation as u8, 0, 0, 0, 0, 0, 0, 0],
    ];
    assert_eq!(wire[..40], fields.concat());
    assert_eq!(wire[40..], [1, 7, 9, 2]);
}

fn exchange(donor: &Path, receiver: &Path, recovered: &Path) {
    let scratch = Scratch::new();
    run_process(donor, &scratch, "export");
    verify_wire(&scratch.0, "first.sulk", FIRST);
    verify_wire(&scratch.0, "next.sulk", NEXT);
    run_process(receiver, &scratch, "receive");
    run_process(recovered, &scratch, "recover");
}

#[test]
fn scoped_transfer_survives_process_restart() {
    // Each invocation starts with a fresh address space. A child uses the
    // same test executable, with its single phase selected by the parent.
    if let Some(phase) = env::var_os(PHASE) {
        let dir = env::current_dir().unwrap();
        match phase.to_str() {
            Some("export") => export_fixtures(&dir),
            Some("receive") => receive_and_revoke(&dir),
            Some("recover") => recover_and_receive(&dir),
            _ => panic!("unknown fixture phase"),
        }
        return;
    }

    let executable = env::current_exe().unwrap();
    exchange(&executable, &executable, &executable);
    if let Some(historical) = env::var_os(HISTORICAL) {
        let historical = PathBuf::from(historical);
        assert!(historical.is_absolute() && historical.is_file());
        exchange(&historical, &executable, &historical);
        exchange(&executable, &historical, &executable);
    }
}
