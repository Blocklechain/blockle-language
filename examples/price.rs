//! Compile a `.rad` file and report what it costs before it runs.
//!
//!     cargo run --example price --release -- program.rad
//!
//! This is the thing an agent wants and cannot get from arbitrary bytecode:
//! the worst-case price of a transaction before signing it.

fn main() {
    let path = match std::env::args().nth(1) {
        Some(p) => p,
        None => {
            eprintln!("usage: price <file.rad>");
            std::process::exit(2);
        }
    };
    let src = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{path}: {e}");
            std::process::exit(2);
        }
    };
    match blockle_radula::compile(&src) {
        Ok(c) => {
            println!("{path}");
            println!("  bytecode           {} bytes", c.code.len());
            println!("  whorl slots        {}", c.slots);
            println!("  worst-case mucus   {}", c.worst_case_mucus);
        }
        Err(e) => {
            eprintln!("{path}: {e}");
            std::process::exit(1);
        }
    }
}
