//! Fogu standard library: the `fogu:*` modules beyond the core built-ins,
//! grouped by area in [`native`]. Every area except `base` and `io` is a cargo
//! feature. Call [`register`] once at startup (the CLI and the C API do).

#[macro_use]
extern crate fogu_core;

pub use fogu_core::{pkg, runtime};

mod host;
pub mod native;

/// Plugs the standard library into the core (idempotent).
pub fn register() {
    fogu_core::host::set(&host::Std);
    const_panics();
}

/// A native function that writes to a value a `const` holds, at a place that
/// does not report it as an error (`value::wr`), stops on the `RefCell`'s own
/// test: never undefined behaviour, but a panic. Say what it means first.
fn const_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if info.to_string().contains("already borrowed") {
                eprintln!("runtime error: {} (a native function tried to)", fogu_core::runtime::value::FROZEN);
            }
            before(info);
        }));
    });
}
