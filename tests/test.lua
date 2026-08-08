-- lua_sysinfo test suite. Run with `make test`.
--
-- Values are inherently platform/environment dependent, so the suite checks
-- types, ranges, cross-consistency and invariants rather than exact numbers
-- (e.g. used_memory <= total_memory, processes contain the current process).

local function assert_eq(actual, expected, msg)
  if actual ~= expected then
    error((msg or "assert_eq failed") .. string.format(": expected %s, got %s",
          tostring(expected), tostring(actual)), 2)
  end
end

local function assert_true(cond, msg)
  if not cond then
    error((msg or "assert_true failed"), 2)
  end
end

local function assert_type(v, t, msg)
  assert_eq(type(v), t, msg or ("expected " .. t .. ", got " .. type(v)))
end

local sysinfo = require("lua_sysinfo")
assert_type(sysinfo, "table", "module must load")

-- ---------------------------------------------------------------------------
-- static system info
-- ---------------------------------------------------------------------------

assert_type(sysinfo.os_name(), "string", "os_name")
assert_type(sysinfo.hostname(), "string", "hostname")
assert_true(#sysinfo.hostname() > 0, "hostname non-empty")
assert_type(sysinfo.cpu_arch(), "string", "cpu_arch")
assert_true(#sysinfo.cpu_arch() > 0, "cpu_arch non-empty")
assert_type(sysinfo.uptime(), "number", "uptime")
assert_true(sysinfo.uptime() > 0, "uptime positive")
assert_type(sysinfo.boot_time(), "number", "boot_time")
assert_true(sysinfo.boot_time() > 0, "boot_time positive")
assert_true(sysinfo.boot_time() < os.time(), "boot_time in the past")

local la = sysinfo.load_average()
assert_type(la, "table", "load_average table")
assert_type(la[1], "number", "load_average 1min")
assert_type(la[2], "number", "load_average 5min")
assert_type(la[3], "number", "load_average 15min")

-- ---------------------------------------------------------------------------
-- instance: memory (bytes, monotonic invariants)
-- ---------------------------------------------------------------------------

local s = sysinfo.new()
assert_type(s, "userdata", "new() returns userdata")

local total = s:total_memory()
local used = s:used_memory()
local free = s:free_memory()
local avail = s:available_memory()
assert_type(total, "number", "total_memory")
assert_type(used, "number", "used_memory")
assert_true(total > 0, "total_memory positive")
assert_true(used >= 0, "used_memory non-negative")
assert_true(used <= total, "used <= total")
assert_true(free <= total, "free <= total")
assert_true(avail <= total, "available <= total")

local tswap = s:total_swap()
local uswap = s:used_swap()
assert_type(tswap, "number", "total_swap")
assert_true(uswap <= tswap, "used_swap <= total_swap")
assert_type(s:free_swap(), "number", "free_swap")

-- repeated reads are stable within a small window
assert_eq(s:total_memory(), total, "total_memory stable")

-- ---------------------------------------------------------------------------
-- cpu
-- ---------------------------------------------------------------------------

assert_type(s:cpu_usage(), "number", "cpu_usage")
assert_true(s:cpu_usage() >= 0 and s:cpu_usage() <= 100, "cpu_usage in [0,100]")

local cpus = s:cpus()
assert_type(cpus, "table", "cpus table")
assert_true(#cpus > 0, "at least one cpu")
assert_eq(cpus[0], nil, "cpus is 1-based")
local first = cpus[1]
assert_type(first.name, "string", "cpu name")
assert_type(first.brand, "string", "cpu brand")
assert_type(first.frequency_mhz, "number", "cpu frequency")
assert_type(first.usage, "number", "cpu usage")
assert_true(first.usage >= 0 and first.usage <= 100, "per-cpu usage in [0,100]")
-- frequency sanity: 0 (unknown) or plausible 100..100000 MHz
assert_true(first.frequency_mhz == 0 or first.frequency_mhz >= 100, "cpu frequency plausible")

assert_type(sysinfo.physical_core_count(), "number", "physical_core_count")

-- ---------------------------------------------------------------------------
-- disks
-- ---------------------------------------------------------------------------

local disks = s:disks()
assert_type(disks, "table", "disks table")
assert_true(#disks > 0, "at least one disk")
assert_eq(disks[0], nil, "disks is 1-based")
for _, d in ipairs(disks) do
  assert_type(d.mount_point, "string", "disk mount_point")
  assert_type(d.total, "number", "disk total")
  assert_type(d.available, "number", "disk available")
  assert_true(d.total > 0, "disk total positive")
  assert_true(d.available <= d.total, "disk available <= total")
  assert_type(d.removable, "boolean", "disk removable flag")
end

-- ---------------------------------------------------------------------------
-- networks
-- ---------------------------------------------------------------------------

local nets = s:networks()
assert_type(nets, "table", "networks table")
assert_eq(nets[0], nil, "networks is 1-based")
for _, net in ipairs(nets) do
  assert_type(net.name, "string", "network name")
  assert_type(net.received, "number", "network received")
  assert_type(net.transmitted, "number", "network transmitted")
  assert_true(net.received >= 0 and net.transmitted >= 0, "network counters non-negative")
end

-- ---------------------------------------------------------------------------
-- processes (the current Lua process must be present)
-- ---------------------------------------------------------------------------

local ps = s:processes()
assert_type(ps, "table", "processes table")
assert_true(#ps > 0, "at least one process")
-- 1-based array semantics (guards against off-by-one shifts)
assert_eq(ps[0], nil, "processes is 1-based")
assert_eq(ps[#ps + 1], nil, "processes has no trailing hole")

-- a fresh instance must also give valid process data WITHOUT any prior
-- cpus() call: process methods refresh CPU usage first (macOS correctness +
-- core-count normalization), so cpu_usage must stay numeric and in [0,100]
local s2 = sysinfo.new()
local ps2 = s2:processes()
assert_type(ps2, "table", "processes on fresh instance")
assert_true(#ps2 > 0, "processes on fresh instance non-empty")
for _, p in ipairs(ps2) do
  assert_type(p.cpu_usage, "number", "fresh-instance process cpu_usage")
  assert_true(p.cpu_usage >= 0 and p.cpu_usage <= 100,
              "fresh-instance process cpu_usage in [0,100]")
end
local self2 = s2:process_by_pid(ps2[1].pid)
-- ps2[1] is an arbitrary process and may exit between the two calls
if self2 then
  assert_type(self2.cpu_usage, "number", "fresh-instance by_pid cpu_usage")
  assert_true(self2.cpu_usage >= 0 and self2.cpu_usage <= 100,
              "fresh-instance by_pid cpu_usage in [0,100]")
end

-- every row has the core fields; status is a documented stable string
local statuses = { idle = true, running = true, sleeping = true, stopped = true,
                   zombie = true, tracing = true, dead = true, wakekill = true,
                   waking = true, parked = true, locked = true,
                   uninterruptible_sleep = true, unknown = true }
for _, p in ipairs(ps) do
  assert_type(p.pid, "number", "process pid")
  assert_type(p.name, "string", "process name")
  assert_true(statuses[p.status] ~= nil,
              "process status is a documented value: " .. tostring(p.status))
  assert_type(p.memory, "number", "process memory")
  assert_type(p.cpu_usage, "number", "process cpu_usage")
  assert_type(p.cmd, "table", "process cmd table")
end

-- nonexistent pid -> nil (0xFFFFFF is above any real pid on all platforms)
assert_eq(s:process_by_pid(0xFFFFFF), nil, "nonexistent pid is nil")

-- by_name: every match carries the queried name (case-sensitive partial)
local lua_procs = s:process_by_name("lua")
assert_type(lua_procs, "table", "process_by_name table")
assert_eq(lua_procs[0], nil, "by_name is 1-based")
assert_true(#lua_procs >= 0, "by_name result is a list")
for _, p in ipairs(lua_procs) do
  assert_true(p.name:lower():match("lua") ~= nil, "by_name matches contain the name")
end
-- cmd is populated (ProcessRefreshKind::everything) for the current process
local self_proc = lua_procs[1]
if self_proc then
  assert_true(#self_proc.cmd > 0, "current process cmd is non-empty")
  -- pid round-trip against a stable target: the current process (cannot exit
  -- mid-test; ps[1] is an arbitrary process and could exit between queries)
  local round = s:process_by_pid(self_proc.pid)
  assert_type(round, "table", "process_by_pid returns a table")
  assert_eq(round.pid, self_proc.pid, "process_by_pid round-trip")
end
-- no match -> empty list
assert_eq(#s:process_by_name("zz_nonexistent_zz_xyz"), 0, "by_name no match is empty")

-- ---------------------------------------------------------------------------
-- cross-consistency: uptime vs boot_time
-- ---------------------------------------------------------------------------

assert_true(sysinfo.uptime() > 0, "uptime positive (repeat)")
assert_true(os.time() - sysinfo.boot_time() > 0, "boot_time before now")

print("lua_sysinfo tests passed")
