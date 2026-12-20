# lua_sysinfo

[English](README.md) | 中文文档

[sysinfo](https://github.com/GuillaumeGomez/sysinfo)（跨平台系统信息库）的 Lua 5.4 绑定：CPU、内存、磁盘、网络、进程——一套 API 通吃 Linux / macOS / Windows，无需 shell 解析 `/proc` 或平台命令。

## 安装

```sh
# 源码编译
make build            # 产出 target/release/lua_sysinfo.{dll,so}
make test             # 运行 Lua 测试套件
make install          # 安装到 LUA_VERSION 对应 lib 目录

# 或通过 LuaRocks（需要 Rust 工具链）
luarocks make lua-sysinfo-scm-1.rockspec
```

## API

### 静态系统信息（无需实例）

```lua
local si = require("lua_sysinfo")

si.os_name()                -- "Linux" / "Windows" / "macOS"
si.os_version()             -- 发行版 / Windows 版本
si.kernel_version()         -- 内核版本
si.hostname()               -- 主机名
si.cpu_arch()               -- "x86_64" / "aarch64" / ...
si.uptime()                 -- 开机时长（秒）
si.boot_time()              -- 开机时间（Unix 纪元秒）
si.physical_core_count()    -- 物理核心数（非逻辑）
si.load_average()           -- {1分钟, 5分钟, 15分钟}
```

### 实例（每次调用自动刷新）

```lua
local s = si.new()

-- 内存（字节）
s:total_memory()  s:used_memory()  s:free_memory()  s:available_memory()
s:total_swap()    s:used_swap()    s:free_swap()

-- CPU
s:cpu_usage()                 -- 全局使用率 0-100
s:cpus()                      -- {{name, brand, frequency_mhz, usage}, ...}

-- 磁盘 / 网络（每次重新枚举）
s:disks()                     -- {{name, mount_point, file_system, total, available, removable}, ...}
s:networks()                  -- {{name, received, transmitted, total_received, total_transmitted}, ...}

-- 进程
s:processes()                 -- 全量 {{pid, name, memory, cpu_usage, status, cmd, exe}, ...}
s:process_by_pid(pid)         -- 单查，无则 nil
s:process_by_name(name)       -- 按名部分匹配列表
```

## 刷新语义（重要）

- **内存**：7 个 getter（`total_memory`/`used_memory`/`free_memory`/
  `available_memory`，`total_swap`/`used_swap`/`free_swap`）共享同一份缓存快照
  ——每秒最多刷新一次，读完整套内存数据只需 1 次系统调用而非 7 次。数值可能滞后最多 1 秒。
- **CPU**：每次调用刷新——开销小（单文件/单 syscall）。
- **进程**：每次调用刷新——**O(进程数) 文件 IO**。监控循环里 `processes()`/`process_by_name()` 建议 ≥1 秒间隔；单查用 `process_by_pid`。每次进程查询都会先刷新 CPU——sysinfo 按 CPU tick 基线计算进程 `cpu_usage`（macOS 必需），且 [0,100] 归一化要除以核心数，缺少 CPU 刷新会导致所有 `cpu_usage` 归零。
- **磁盘**：每次重新枚举（无持久状态）。
- **网络计数器**：实例上跨调用保持——`received`/`transmitted` 是距上次 `networks()` 调用的增量（首次调用为 0）；`total_*` 是累计值。
- `cpu_usage()` 进程启动后**首次调用返回 100**（无前值算差值）——sysinfo 已知行为，首读忽略。进程 `cpu_usage` 同理首次查询为 0（无基线），且已归一化到 [0, 100]（sysinfo 在 Linux 上报告上限为 核数×100）。
- `pid` 是正整数（Unix 上 ≤ 2^31−1）；`cpu frequency_mhz` 在部分平台可能为 0（ARM/WSL2/容器）。

## 性能

与原生 sysinfo 的单次调用桥接开销（`make bench` 实测，随机器变化）：

| 操作 | native | lua | 比率 |
|------|--------|-----|------|
| 内存（刷新+总量） | ~µs | ~µs | 实测 |
| 进程（刷新+计数） | ~ms | ~ms | 实测 |
| 磁盘（枚举） | ~µs | ~µs | 实测 |

主导成本是底层 OS 查询本身，而非 Lua 桥接。

## 设计要点

- **模块模式**：链接宿主 Lua（不内嵌 VM），任意 Lua 5.4 进程 `require("lua_sysinfo")` 可用。
- **纯 Rust**：sysinfo 各平台原生实现，不调用外部命令。
- **进程行**：`pid`（数字）、`name`、`status`（稳定小写字符串：`running`/`sleeping`/`zombie`/...）、`memory`（字节）、`cpu_usage`（0-100）、`cmd`（argv 表）、`exe`（路径，可用时）。

## 测试与 CI

- `tests/test.lua` — 类型/范围/不变量检查（used ≤ total、单核 usage ∈ [0,100]、进程行完整、by_pid 往返、不存在 pid → nil）。
- `tests/lua_tests.rs` — 在 `cargo test` 内跑 Lua 套件。
- CI（GitHub Actions）：Linux / macOS / Windows 三平台构建 + Lua 测试 + Rust 测试 + 基准；打 tag 自动出预编译产物。

## License

MITNC-1.0
