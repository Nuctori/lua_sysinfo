-- lua_sysinfo benchmark (bridge overhead). Output is `name=value` lines
-- consumed by `make bench` (see the awk comparison in the Makefile).

local sysinfo = require("lua_sysinfo")

local function bench(fn, n)
  fn()
  local t0 = os.clock()
  for _ = 1, n do fn() end
  local dt = os.clock() - t0
  return dt / n * 1e9 -- ns per op
end

-- memory: new + total_memory per call (mirrors bench_native.rs)
local mem_ns = bench(function()
  local s = sysinfo.new()
  return s:total_memory()
end, 200)

-- processes: new + refresh + count per call (mirrors bench_native.rs)
local procs_ns = bench(function()
  local s = sysinfo.new()
  return #s:processes()
end, 5)

-- disks: enumerate per call (mirrors bench_native.rs)
local disks_ns = bench(function()
  local s = sysinfo.new()
  return #s:disks()
end, 20)

print(string.format("mem_ns=%.0f", mem_ns))
print(string.format("procs_ns=%.0f", procs_ns))
print(string.format("disks_ns=%.0f", disks_ns))
