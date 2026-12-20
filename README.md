# lua_sysinfo

[中文文档](README_zh.md) | English

Lua 5.4 bindings for [sysinfo](https://github.com/GuillaumeGomez/sysinfo) — a
cross-platform system information library (CPU, memory, disks, networks,
processes). One API for Linux, macOS and Windows; no shelling out to
`/proc` or platform commands.

## Install

```sh
# from source
make build            # target/release/lua_sysinfo.{dll,so}
make test             # run the Lua test suite
make install          # into LUA_VERSION lib dir

# via LuaRocks (requires a Rust toolchain + cargo)
luarocks make lua-sysinfo-scm-1.rockspec
```

## API

### Static system info (no instance)

```lua
local si = require("lua_sysinfo")

si.os_name()                -- "Linux" / "Windows" / "macOS"
si.os_version()             -- distribution / Windows build
si.kernel_version()         -- kernel version
si.hostname()               -- machine hostname
si.cpu_arch()               -- "x86_64", "aarch64", ...
si.uptime()                 -- seconds since boot
si.boot_time()              -- unix epoch seconds of boot
si.physical_core_count()    -- physical (not logical) cores
si.load_average()           -- {1min, 5min, 15min}
```

### Instance (refresh-on-call)

```lua
local s = si.new()

-- memory (bytes)
s:total_memory()  s:used_memory()  s:free_memory()  s:available_memory()
s:total_swap()    s:used_swap()    s:free_swap()

-- cpu
s:cpu_usage()                 -- global usage 0-100
s:cpus()                      -- {{name, brand, frequency_mhz, usage}, ...}

-- disks / networks (re-enumerated per call)
s:disks()                     -- {{name, mount_point, file_system, total, available, removable}, ...}
s:networks()                  -- {{name, received, transmitted, total_received, total_transmitted}, ...}

-- processes
s:processes()                 -- full list {{pid, name, memory, cpu_usage, status, cmd, exe}, ...}
s:process_by_pid(pid)         -- one process or nil
s:process_by_name(name)       -- partial-match list
```

## Refresh semantics (important)

- **Memory**: the 7 getters (`total_memory`/`used_memory`/`free_memory`/
  `available_memory`, `total_swap`/`used_swap`/`free_swap`) share one cached
  snapshot — refreshed at most once per second, so a full memory read costs 1
  system call instead of 7. Values may be up to 1s stale.
- **CPU**: refreshed on every call — cheap (single files/syscalls).
- **Processes**: refreshed on every call — **O(#processes) file I/O**. Call
  `processes()`/`process_by_name()` at ≥1s intervals in monitoring loops;
  prefer `process_by_pid` for single lookups. Each process call also refreshes
  CPU usage first — sysinfo computes per-process `cpu_usage` against the CPU
  tick baseline (required on macOS) and the [0,100] normalization divides by
  the core count, so a missing CPU refresh zeroes out every `cpu_usage`.
- **Disks**: re-enumerated per call (no persistent state).
- **Network counters**: kept across calls on the instance — `received`/
  `transmitted` are deltas since the previous `networks()` call (0 on the
  first call); `total_*` are cumulative.
- `cpu_usage()` returns 100 on the *first* call after process start (no prior
  sample for a delta) — a known sysinfo behavior; ignore the first reading.
  Process `cpu_usage` is similarly 0 on first query (no baseline), and is
  normalized to [0, 100] (sysinfo reports up to num_cpus × 100 on Linux).
- `pid` is a positive integer (≤ 2^31−1 on Unix); `cpu frequency_mhz` may be
  0 on platforms that don't expose it (ARM/WSL2/containers).

## Performance

Per-op bridge overhead vs native sysinfo (`make bench`):

| op | native | lua | ratio |
|----|--------|-----|-------|
| memory (refresh+total) | ~µs | ~µs | ~Nx |
| processes (refresh+count) | ~ms | ~ms | ~Nx |
| disks (enumerate) | ~µs | ~µs | ~Nx |

The dominant cost is the underlying OS query, not the Lua bridge; ratios are
measured per machine.

## Design notes

- **Module mode**: links the host Lua (no vendored VM), works in any Lua 5.4
  process via `require("lua_sysinfo")`.
- **Pure Rust**: sysinfo's native implementations per platform, no external
  commands, no C build deps beyond what sysinfo needs.
- **Process rows**: `pid` (number), `name`, `status` (stable lowercase
  strings: `running`, `sleeping`, `zombie`, ...), `memory` (bytes),
  `cpu_usage` (0-100), `cmd` (argv table), `exe` (path, when available).

## Tests & CI

- `tests/test.lua` — type/range/invariant checks (used ≤ total memory,
  per-cpu usage in [0,100], process rows complete, by_pid round-trip,
  nonexistent pid → nil).
- `tests/lua_tests.rs` — runs the Lua suite inside `cargo test`.
- CI (GitHub Actions): build + Lua tests + Rust tests + bench on
  Linux / macOS / Windows. Releases build prebuilt artifacts per tag.

## License

MITNC-1.0
