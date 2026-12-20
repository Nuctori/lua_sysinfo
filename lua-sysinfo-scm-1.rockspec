package = "lua-sysinfo"
version = "scm-1"
source = {
  url = "git+https://github.com/Nuctori/lua_sysinfo",
}
description = {
  summary = "Lua bindings for sysinfo (cross-platform system information)",
  detailed = "Lua C extension exposing the sysinfo Rust library: CPU (usage, " ..
             "frequency, count), memory & swap, disks, networks, load average " ..
             "and processes (by pid/name/full list). Works on Linux, macOS and " ..
             "Windows from a single API.",
  license = "LicenseRef-MITNC-1.0",
  homepage = "https://github.com/Nuctori/lua_sysinfo",
}
dependencies = {
  "lua >= 5.4",
}
build = {
  type = "make",
  build_target = "build",
  install_target = "install",
  build_variables = {
    LUA_VERSION = "$(LUA_VERSION)",
    PREFIX = "$(PREFIX)",
  },
}
