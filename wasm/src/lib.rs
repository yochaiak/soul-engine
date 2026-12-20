//! Narrow scalar-only adapter. Each instance owns exactly one private Engine.
#![forbid(unsafe_op_in_unsafe_fn)]
use soul_runtime::transfer::Engine;
use std::cell::RefCell;
thread_local! {static STATE:RefCell<Engine>=RefCell::new(Engine::default());}
fn apply(f: impl FnOnce(&mut Engine) -> i32) -> i32 {
    STATE.with(|s| f(&mut s.borrow_mut()))
}
#[no_mangle]
pub extern "C" fn learn(a: u32, b: u32, c: u32, d: u32) -> i32 {
    let bits = a as u128 | (b as u128) << 32 | (c as u128) << 64 | (d as u128) << 96;
    apply(|e| e.learn(bits).map_or(-1, i32::from))
}
#[no_mangle]
pub extern "C" fn profile() -> i32 {
    apply(|e| {
        e.experience()
            .profile()
            .map_or(-1, |p| i32::from_be_bytes(p.bytes()))
    })
}
#[no_mangle]
pub extern "C" fn load(p: u32, add: u32) -> i32 {
    apply(|e| {
        match add {
            0 => e.import(&p.to_be_bytes()),
            1 => e.alternative(&p.to_be_bytes()),
            _ => return -1,
        }
        .map_or(-1, |_| 0)
    })
}
#[no_mangle]
pub extern "C" fn restore() -> i32 {
    apply(|e| e.restore().map_or(-1, |_| 0))
}
#[no_mangle]
pub extern "C" fn reset() {
    apply(|e| {
        e.reset();
        0
    });
}
#[no_mangle]
pub extern "C" fn observe(x: u32, y: u32) -> i32 {
    if x >= 128 || y > 1 {
        return -1;
    }
    apply(|e| e.observe(x as u8, y as u8).map_or(-1, |_| 0))
}
#[no_mangle]
pub extern "C" fn predict(x: u32) -> i32 {
    if x >= 128 {
        return -1;
    }
    apply(|e| e.predict(x as u8) as i32)
}
#[no_mangle]
pub extern "C" fn rank(i: u32) -> i32 {
    apply(|e| e.ranks().nth(i as usize).map_or(-1, i32::from))
}
#[no_mangle]
pub extern "C" fn state_bytes() -> u32 {
    std::mem::size_of::<Engine>() as u32
}
