//! Native sysinfo benchmark — baseline for the Lua binding overhead.
//! Output format is `name=value` lines consumed by `make bench`.
//!
//! The Lua binding refreshes on every call, so the native baseline does the
//! same (construct + refresh + read per iteration).

use std::time::Instant;
use sysinfo::{Disks, System};

fn main() {
    // memory: refresh + total_memory per call
    let t = Instant::now();
    let runs = 1000;
    let mut acc = 0u64;
    for _ in 0..runs {
        let mut sys = System::new();
        sys.refresh_memory();
        acc += sys.total_memory();
    }
    let mem_ns = t.elapsed().as_nanos() as f64 / runs as f64;

    // processes: refresh + count per call
    let t = Instant::now();
    let runs = 50;
    let mut accp = 0usize;
    for _ in 0..runs {
        let mut sys = System::new();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        accp += sys.processes().len();
    }
    let procs_ns = t.elapsed().as_nanos() as f64 / runs as f64;

    // disks: enumerate per call
    let t = Instant::now();
    let runs = 100;
    let mut accd = 0usize;
    for _ in 0..runs {
        let disks = Disks::new_with_refreshed_list();
        accd += disks.list().len();
    }
    let disks_ns = t.elapsed().as_nanos() as f64 / runs as f64;

    println!("mem_ns={mem_ns:.0}");
    println!("procs_ns={procs_ns:.0}");
    println!("disks_ns={disks_ns:.0}");
    println!("acc={acc}+{accp}+{accd}");
}
