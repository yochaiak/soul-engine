// SPDX-License-Identifier: AGPL-3.0-only
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{self, Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = env::temp_dir().join(format!("soul-scoped-host-{}-{stamp}", process::id()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(command: &str, store: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_soul-scoped-host"))
        .arg(command)
        .arg(store)
        .output()
        .unwrap()
}

fn passed(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn staged_exit_preserves_committed_state_and_recovery_preserves_predictions() {
    let scratch = Scratch::new();
    let store = scratch.0.join("store");
    let committed = store.join("committed");
    let staged = store.join("staged");

    let before = run("start", &store);
    passed(&before);
    assert_eq!(
        before.stdout,
        b"128 fixture predictions 96969696969696969696969696969696\n"
    );
    let original = fs::read(&committed).unwrap();

    passed(&run("stage", &store));
    let replacement = fs::read(&staged).unwrap();
    assert_eq!(fs::read(&committed).unwrap(), original);

    // A short staging write cannot replace the trusted committed record.
    fs::write(&staged, &replacement[..replacement.len() / 2]).unwrap();
    let truncated = fs::read(&staged).unwrap();
    let refused = run("recover", &store);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("record version or length"));
    assert_eq!(fs::read(&committed).unwrap(), original);
    assert_eq!(fs::read(&staged).unwrap(), truncated);

    // Restore the known-good staged fixture to exercise normal process recovery.
    fs::write(&staged, &replacement).unwrap();
    for _ in 0..2 {
        let recovered = run("recover", &store);
        passed(&recovered);
        assert_eq!(recovered.stdout, before.stdout);
        assert_eq!(recovered.stderr, b"Refused generation 2 at floor 2\n");
        assert_eq!(fs::read(&committed).unwrap(), replacement);
        assert!(!staged.exists());
    }

    let obsolete_update = run("stage", &store);
    assert!(!obsolete_update.status.success());
    assert_eq!(fs::read(&committed).unwrap(), replacement);
    assert!(!staged.exists());
}
