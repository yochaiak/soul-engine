mod numeric;
use soul_runtime::transfer::{Engine, ROWS};
use std::io::{self, BufRead, Write};
fn number(s: &str) -> Option<u8> {
    s.parse().ok().filter(|n: &u8| n.to_string() == s)
}
fn handle(state: &mut Engine, line: &str) -> Option<String> {
    let args: Vec<_> = line.split_ascii_whitespace().collect();
    match &args[..] {
        ["learn", table] if table.len() == ROWS => {
            let mut bits = 0u128;
            for (i, c) in table.bytes().enumerate() {
                match c {
                    b'0' => {}
                    b'1' => bits |= 1u128 << i,
                    _ => return None,
                }
            }
            state.learn(bits).ok()?;
            let e = state.experience();
            return Some(format!("ok {} {}", e.count(), e.orders()));
        }
        ["export"] => {
            return Some(format!(
                "{:08x}",
                u32::from_be_bytes(state.experience().profile().ok()?.bytes())
            ))
        }
        [verb @ ("import" | "union"), hex]
            if hex.len() == 8 && hex.bytes().all(|c| c.is_ascii_hexdigit()) =>
        {
            let bytes = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
            if *verb == "import" {
                state.import(&bytes)
            } else {
                state.alternative(&bytes)
            }
            .ok()?;
        }
        ["observe", x, y] => state.observe(number(x)?, number(y)?).ok()?,
        ["restore"] => state.restore().ok()?,
        ["reset"] => state.reset(),
        ["predict"] => {
            let ranks = state
                .ranks()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(",");
            let labels: String = (0..ROWS)
                .map(|i| match state.predict(i as u8) {
                    0 => '0',
                    1 => '1',
                    _ => '?',
                })
                .collect();
            return Some(format!(
                "{} {labels}",
                if ranks.is_empty() { "-" } else { &ranks }
            ));
        }
        ["size"] => return Some(std::mem::size_of::<Engine>().to_string()),
        _ => return None,
    }
    Some("ok".to_owned())
}
fn main() -> std::process::ExitCode {
    if std::env::args().len() > 1 {
        return numeric::main();
    }
    let mut state = Engine::default();
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let Ok(line) = line else {
            return std::process::ExitCode::FAILURE;
        };
        let msg = handle(&mut state, &line);
        if writeln!(out, "{}", msg.as_deref().unwrap_or("error"))
            .and_then(|_| out.flush())
            .is_err()
        {
            return std::process::ExitCode::FAILURE;
        }
    }
    std::process::ExitCode::SUCCESS
}
