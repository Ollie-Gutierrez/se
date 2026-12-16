-- LuaUnit specs for the pure adapter core. Run: lua spec/core_spec.lua (from adapters/maki)
package.path = "lua/?.lua;" .. package.path
local lu = require("luaunit")
local core = require("se.core")

function test_write_tools_and_paths()
  lu.assertTrue(core.is_write("edit"))
  lu.assertFalse(core.is_write("read"))
  lu.assertEquals(core.path_of({ path = "src/a.rs" }), "src/a.rs")
  lu.assertNil(core.path_of({ path = "" }))
  lu.assertNil(core.path_of(nil))
end

function test_tail()
  lu.assertEquals(core.tail("a\nb\nc\n", 2), "b\nc")
  lu.assertEquals(core.tail("", 3), "")
end

function test_stop_rule()
  local s = core.new_state()
  local goal = { command = { "se", "gate", "full" } }
  lu.assertNil(core.stop_message(s, nil), "no goal, no continue")
  lu.assertStrContains(core.stop_message(s, goal), "se gate full")
  core.on_gate(s, "full", true)
  lu.assertNil(core.stop_message(s, goal), "green and clean")
  core.on_write(s)
  lu.assertNotNil(core.stop_message(s, goal), "a write after green needs a new full gate")
  core.on_gate(s, "fast", true)
  lu.assertNotNil(core.stop_message(s, goal), "fast is not the goal")
  core.on_gate(s, "full", false)
  lu.assertNotNil(core.stop_message(s, goal))
end

os.exit(lu.LuaUnit.run())
