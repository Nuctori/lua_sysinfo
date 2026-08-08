//! `lua_sysinfo` — Lua bindings for [sysinfo](https://github.com/GuillaumeGomez/sysinfo),
//! a cross-platform system information library.
//!
//! Module mode: links the host Lua (never vendored), so the module can be
//! `require`d from any Lua 5.4 process.
//!
//! Refresh semantics: the 7 memory getters (total/used/free/available memory,
//! total/used/free swap) share one cached snapshot — `refresh_memory()` runs
//! at most once per second, so reading the whole set costs 1 system call
//! instead of 7. CPU queries refresh on every call (cheap); process queries
//! refresh on every call too but that is O(#processes) file
//! I/O — call `processes()`/`process_by_name()` sparingly (>=1s intervals).
//! Process methods also refresh CPU usage first: sysinfo computes per-process
//! CPU usage against the CPU tick baseline (required on macOS), and the
//! [0,100] normalization divides by the core count, so a missing CPU refresh
//! would zero out every `cpu_usage` value.
//! Network counters are kept across calls so deltas are meaningful.

use mlua::prelude::*;
use std::ffi::OsStr;
use std::time::{Duration, Instant};
use sysinfo::{Disks, Networks, ProcessesToUpdate, ProcessRefreshKind, System};

/// Memory values are refreshed at most once per window. A 1s window keeps
/// monitoring loops current while collapsing the 7 memory getters into a
/// single OS query.
const MEMORY_REFRESH_INTERVAL: Duration = Duration::from_secs(1);

struct LuaSysInfo {
    sys: System,
    networks: Networks,
    /// Monotonic timestamp of the last explicit `sys.refresh_memory()`.
    /// `None` until the first memory getter runs, so the first read always
    /// hits the OS instead of returning uninitialized data.
    last_memory_refresh: Option<Instant>,
}

impl LuaSysInfo {
    /// Lazily refresh memory, at most once per `MEMORY_REFRESH_INTERVAL`.
    ///
    /// All 7 memory getters share this single refresh: reading the full
    /// memory set costs 1 system call instead of 7 (one `/proc/meminfo` read
    /// on Linux, one sysctl / GlobalMemoryStatusEx batch on macOS/Windows).
    fn ensure_memory_fresh(&mut self) {
        let expired = match self.last_memory_refresh {
            Some(t) => t.elapsed() >= MEMORY_REFRESH_INTERVAL,
            None => true,
        };
        if expired {
            self.sys.refresh_memory();
            self.last_memory_refresh = Some(Instant::now());
        }
    }
}

impl mlua::UserData for LuaSysInfo {
    fn add_methods<M: mlua::UserDataMethods<Self>>(methods: &mut M) {
        // -- memory ---------------------------------------------------------

        methods.add_method_mut("total_memory", |_, this, ()| {
            this.ensure_memory_fresh();
            Ok(this.sys.total_memory())
        });
        methods.add_method_mut("used_memory", |_, this, ()| {
            this.ensure_memory_fresh();
            Ok(this.sys.used_memory())
        });
        methods.add_method_mut("free_memory", |_, this, ()| {
            this.ensure_memory_fresh();
            Ok(this.sys.free_memory())
        });
        methods.add_method_mut("available_memory", |_, this, ()| {
            this.ensure_memory_fresh();
            Ok(this.sys.available_memory())
        });
        methods.add_method_mut("total_swap", |_, this, ()| {
            this.ensure_memory_fresh();
            Ok(this.sys.total_swap())
        });
        methods.add_method_mut("used_swap", |_, this, ()| {
            this.ensure_memory_fresh();
            Ok(this.sys.used_swap())
        });
        methods.add_method_mut("free_swap", |_, this, ()| {
            this.ensure_memory_fresh();
            Ok(this.sys.free_swap())
        });

        // -- cpu ------------------------------------------------------------

        methods.add_method_mut("cpu_usage", |_, this, ()| {
            this.sys.refresh_cpu_usage();
            Ok(this.sys.global_cpu_usage() as f64)
        });
        methods.add_method_mut("cpus", |lua, this, ()| {
            this.sys.refresh_cpu_usage();
            let cpus = this.sys.cpus();
            let arr = lua.create_table_with_capacity(cpus.len(), 0)?;
            for (i, cpu) in cpus.iter().enumerate() {
                let row = lua.create_table()?;
                row.set("name", cpu.name())?;
                row.set("brand", cpu.brand())?;
                row.set("frequency_mhz", cpu.frequency())?;
                row.set("usage", cpu.cpu_usage() as f64)?;
                arr.set(i + 1, row)?;
            }
            Ok(arr)
        });

        // -- disks ----------------------------------------------------------

        methods.add_method("disks", |lua, _, ()| {
            let disks = Disks::new_with_refreshed_list();
            let arr = lua.create_table_with_capacity(disks.list().len(), 0)?;
            for (i, disk) in disks.list().iter().enumerate() {
                let row = lua.create_table()?;
                row.set("name", disk.name().to_string_lossy().into_owned())?;
                row.set("mount_point", disk.mount_point().to_string_lossy().into_owned())?;
                row.set("file_system", disk.file_system().to_string_lossy().into_owned())?;
                row.set("total", disk.total_space())?;
                row.set("available", disk.available_space())?;
                row.set("removable", disk.is_removable())?;
                arr.set(i + 1, row)?;
            }
            Ok(arr)
        });

        // -- networks -------------------------------------------------------

        methods.add_method_mut("networks", |lua, this, ()| {
            // refresh(true) recomputes deltas against the previous sample,
            // so `received`/`transmitted` are meaningful per-call throughput.
            this.networks.refresh(true);
            let arr = lua.create_table_with_capacity(this.networks.list().len(), 0)?;
            for (i, (name, net)) in this.networks.list().iter().enumerate() {
                let row = lua.create_table()?;
                row.set("name", name.as_str())?;
                row.set("received", net.received())?;
                row.set("transmitted", net.transmitted())?;
                row.set("total_received", net.total_received())?;
                row.set("total_transmitted", net.total_transmitted())?;
                arr.set(i + 1, row)?;
            }
            Ok(arr)
        });

        // -- processes ------------------------------------------------------

        methods.add_method_mut("processes", |lua, this, ()| {
            // CPU first: per-process cpu_usage is computed against the CPU tick
            // baseline (macOS) and normalized by cpus().len(), so a process
            // query on a fresh instance must refresh CPUs or every value is 0.
            this.sys.refresh_cpu_usage();
            this.sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing()
                    .with_cpu()
                    .with_memory()
                    .with_cmd(sysinfo::UpdateKind::Always)
                    .with_exe(sysinfo::UpdateKind::Always),
            );
            let processes = this.sys.processes();
            let num_cpus = this.sys.cpus().len();
            let arr = lua.create_table_with_capacity(processes.len(), 0)?;
            for (i, (_, p)) in processes.iter().enumerate() {
                arr.set(i + 1, process_row(lua, p, num_cpus)?)?;
            }
            Ok(arr)
        });
        methods.add_method_mut("process_by_pid", |lua, this, pid: u32| {
            // See `processes`: CPU baseline + core count required for a correct
            // per-process cpu_usage (macOS computes it against CPU tick deltas).
            this.sys.refresh_cpu_usage();
            this.sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing()
                    .with_cpu()
                    .with_memory()
                    .with_cmd(sysinfo::UpdateKind::Always)
                    .with_exe(sysinfo::UpdateKind::Always),
            );
            let num_cpus = this.sys.cpus().len();
            match this.sys.process(sysinfo::Pid::from_u32(pid)) {
                Some(p) => Ok(Some(process_row(lua, p, num_cpus)?)),
                None => Ok(None),
            }
        });
        methods.add_method_mut("process_by_name", |lua, this, name: String| {
            // See `processes`: CPU baseline + core count required for a correct
            // per-process cpu_usage (macOS computes it against CPU tick deltas).
            this.sys.refresh_cpu_usage();
            this.sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing()
                    .with_cpu()
                    .with_memory()
                    .with_cmd(sysinfo::UpdateKind::Always)
                    .with_exe(sysinfo::UpdateKind::Always),
            );
            let matches: Vec<_> = this.sys.processes_by_name(OsStr::new(&name)).collect();
            let num_cpus = this.sys.cpus().len();
            let arr = lua.create_table_with_capacity(matches.len(), 0)?;
            for (i, p) in matches.iter().enumerate() {
                arr.set(i + 1, process_row(lua, p, num_cpus)?)?;
            }
            Ok(arr)
        });
    }
}

/// Converts a sysinfo Process into a Lua table. `num_cpus` normalizes the
/// process cpu_usage (sysinfo reports up to num_cpus*100 on Linux) into [0,100].
fn process_row(lua: &Lua, p: &sysinfo::Process, num_cpus: usize) -> LuaResult<LuaTable> {
    let row = lua.create_table()?;
    row.set("pid", p.pid().as_u32())?;
    row.set("name", p.name().to_string_lossy().into_owned())?;
    row.set("memory", p.memory())?;
    row.set("virtual_memory", p.virtual_memory())?;
    let usage = if num_cpus > 0 {
        (p.cpu_usage() / num_cpus as f32).clamp(0.0, 100.0) as f64
    } else {
        0.0
    };
    row.set("cpu_usage", usage)?;
    row.set("status", process_status(p.status()))?;
    if let Some(exe) = p.exe() {
        row.set("exe", exe.to_string_lossy().into_owned())?;
    }
    let cmd = p.cmd();
    let t = lua.create_table_with_capacity(cmd.len(), 0)?;
    for (i, arg) in cmd.iter().enumerate() {
        t.set(i + 1, arg.to_string_lossy().into_owned())?;
    }
    row.set("cmd", t)?;
    Ok(row)
}

/// Maps a sysinfo ProcessStatus to a stable lowercase string.
fn process_status(status: sysinfo::ProcessStatus) -> &'static str {
    use sysinfo::ProcessStatus;
    match status {
        ProcessStatus::Idle => "idle",
        ProcessStatus::Run => "running",
        ProcessStatus::Sleep => "sleeping",
        ProcessStatus::Stop => "stopped",
        ProcessStatus::Zombie => "zombie",
        ProcessStatus::Tracing => "tracing",
        ProcessStatus::Dead => "dead",
        ProcessStatus::Wakekill => "wakekill",
        ProcessStatus::Waking => "waking",
        ProcessStatus::Parked => "parked",
        ProcessStatus::LockBlocked => "locked",
        ProcessStatus::UninterruptibleDiskSleep => "uninterruptible_sleep",
        _ => "unknown",
    }
}

// ---------------------------------------------------------------------------
// module entry
// ---------------------------------------------------------------------------

#[mlua::lua_module]
fn lua_sysinfo(lua: &Lua) -> LuaResult<LuaTable> {
    let exports = lua.create_table()?;

    // instance constructor
    let new = lua.create_function(|lua, ()| {
        lua.create_userdata(LuaSysInfo {
            sys: System::new(),
            networks: Networks::new_with_refreshed_list(),
            last_memory_refresh: None,
        })
    })?;
    exports.set("new", new)?;

    // -- static system info (no instance needed) ----------------------------

    macro_rules! static_info {
        ($name:literal, $f:expr) => {
            let v = lua.create_function(move |_, ()| Ok($f))?;
            exports.set($name, v)?;
        };
    }
    static_info!("os_name", System::name().unwrap_or_default());
    static_info!("os_version", System::os_version().unwrap_or_default());
    static_info!("kernel_version", System::kernel_version().unwrap_or_default());
    static_info!("hostname", System::host_name().unwrap_or_default());
    static_info!("boot_time", System::boot_time());
    static_info!("cpu_arch", System::cpu_arch());
    static_info!("physical_core_count", System::physical_core_count());

    // uptime must be live per call, not frozen at require() time
    let uptime = lua.create_function(|_, ()| Ok(System::uptime()))?;
    exports.set("uptime", uptime)?;

    // load average as {1min, 5min, 15min} (zeros on unsupported platforms)
    let load_average = lua.create_function(|lua, ()| {
        let arr = lua.create_table()?;
        let la = System::load_average();
        arr.set(1, la.one)?;
        arr.set(2, la.five)?;
        arr.set(3, la.fifteen)?;
        Ok(arr)
    })?;
    exports.set("load_average", load_average)?;

    Ok(exports)
}
