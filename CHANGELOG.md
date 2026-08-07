# Changelog

## [0.1.0] - 2025-08-08

Initial release.

- Static system info: `os_name`, `os_version`, `kernel_version`, `hostname`,
  `cpu_arch`, `uptime`, `boot_time`, `physical_core_count`, `load_average`
- Instance (refresh-on-call): memory/swap (7 getters), `cpu_usage`, `cpus`,
  `disks`, `networks`
- Processes: `processes` (full list), `process_by_pid`, `process_by_name`
  (partial match), stable lowercase `status` strings
- Pure Rust (sysinfo 0.36), module mode for host Lua 5.4
- Lua test suite (type/range/invariant checks), `cargo test` integration,
  CI on Linux/macOS/Windows, bench vs native sysinfo
