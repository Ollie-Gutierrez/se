-- Specs for question routing and review gate checks. Run: lua spec/packets_spec.lua (from adapters/maki)
package.path = "lua/?.lua;" .. package.path
local lu = require("luaunit")
local core = require("se.core")

function test_STR_032_child_question_waits_on_owner_other_systems_continue()
  local questions = {
    { id = "Q1", system = "child", route = "owner", status = "open" },
  }
  lu.assertTrue(core.waiting_on_owner(questions, "child"))
  lu.assertFalse(core.waiting_on_owner(questions, "parent"))
  lu.assertTrue(core.can_continue(questions, "parent"))
  lu.assertFalse(core.can_continue(questions, "child"))
end

function test_STR_032_agent_routed_question_does_not_wait_on_owner()
  local questions = { { id = "Q2", system = "child", route = "agent", status = "open" } }
  lu.assertFalse(core.waiting_on_owner(questions, "child"))
end

function test_STR_027_gate_without_review_record_fails()
  local ok, missing = core.check_gates({ "SRR", "PDR" }, { { gate = "SRR" } })
  lu.assertFalse(ok)
  lu.assertEquals(missing, { "PDR" })
end

function test_STR_027_all_gates_reviewed_passes()
  local ok = core.check_gates({ "SRR" }, { { gate = "SRR" } })
  lu.assertTrue(ok)
end

os.exit(lu.LuaUnit.run())
