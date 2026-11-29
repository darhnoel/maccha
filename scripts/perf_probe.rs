//! Instruction-count probe: `perf_probe <file.mmd> <iterations>`.
//!
//! Renders the file `iterations` times with `mermaidrs::render`. It is copied
//! into `examples/` of each worktree by `scripts/instruction_budget.py`, so it
//! may only use API that exists at tag `m0`.

use std::hint::black_box;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let [_, path, iterations] = args.as_slice() else {
        eprintln!("usage: perf_probe <file.mmd> <iterations>");
        return ExitCode::from(2);
    };
    let Ok(iterations) = iterations.parse::<u32>() else {
        eprintln!("perf_probe: iterations must be a non-negative integer");
        return ExitCode::from(2);
    };
    let input = match std::fs::read_to_string(path) {
        Ok(input) => input,
        Err(err) => {
            eprintln!("perf_probe: cannot read {path}: {err}");
            return ExitCode::from(2);
        }
    };
    for _ in 0..iterations {
        match mermaidrs::render(black_box(&input)) {
            Ok(svg) => {
                black_box(svg);
            }
            Err(err) => {
                eprintln!("perf_probe: render failed: {err}");
                return ExitCode::from(1);
            }
        }
    }
    ExitCode::SUCCESS
}
