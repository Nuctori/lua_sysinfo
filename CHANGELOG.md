# Changelog

## [0.2.0] - 2026-08-09
### Fixed

- Process methods (`processes`, `process_by_pid`, `process_by_name`) now
  refresh CPU usage first: per-process `cpu_usage` is computed against the
  CPU tick baseline (required on macOS) and normalized by the core count, so
  querying a fresh instance without a prior `cpus()` call returned all-zero
  (or wrong) `cpu_usage` values.

### Changed

- Memory getters (`total_memory`/`used_memory`/`free_memory`/
  `available_memory`/`total_swap`/`used_swap`/`free_swap`) now share one
  cached snapshot refreshed at most once per second — reading the whole
  memory set costs 1 OS query instead of one `refresh_memory()` per getter
  call (7 system calls per monitoring loop).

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

## [0.2.0] - 2026-08-09

- （自上次发布无已完成任务）

v0.2.0：修复进程 cpu_usage 未先刷新 CPU tick 基线导致全零/错误的问题（processes/process_by_pid/process_by_name 先 refresh_cpu_usage），并将 7 个内存 getter 收敛为 1 秒共享快照。
