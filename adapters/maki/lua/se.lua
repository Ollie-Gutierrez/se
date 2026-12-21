-- se adapter for maki: tools for agents, and in-session enforcement when a
-- session runs an se action (SE_ACTION set). It makes no decisions: the se
-- core decides and verifies; this only refuses early to save tokens.
local core = require("se.core")

local M = {}

local BIN = maki.uv.os_getenv("SE_BIN") or "se"
local state = core.new_state()
local cached_action

local function se(args, timeout_ms)
  local id, err = maki.fn.jobstart(core.argv(BIN, args), { cwd = maki.uv.os_getenv("SE_ROOT"), tail = 1024 })
  if not id then
    return nil, nil, err
  end
  local res, werr = maki.fn.jobwait(id, timeout_ms or 30000)
  if not res then
    return nil, nil, werr
  end
  return res.exit_code, res.stdout or ""
end

local function decode(text)
  return maki.json.decode(text or "", { luanil = { object = true, array = true } })
end

local function action()
  if cached_action == nil then
    cached_action = false
    local path = maki.uv.os_getenv("SE_ACTION")
    if path then
      local text = maki.fs.read(path)
      cached_action = (text and decode(text)) or false
    end
  end
  return cached_action or nil
end

local function register_tools()
  maki.api.register_tool({
    name = "se_gate",
    description = [[Run the project's gate through se and return the result.
- mode fast: format, lint, types, architecture rules (about 30 s).
- mode test: all tests.
- mode full: fast and test; green full is the definition of done.
Returns "green" or "red" with the end of the output, and the se check
findings when they fail the gate. Use this instead of a shell.]],
    permission = "run",
    timeout = 1800,
    schema = {
      type = "object",
      properties = {
        mode = { type = "string", enum = { "fast", "test", "full" }, description = "Gate mode", required = true },
      },
    },
    handler = function(input)
      local mode = input.mode or "full"
      local code, out, err = se({ "gate", mode, "--json" }, 1800000)
      if not code then
        return { llm_output = "error: cannot run se: " .. tostring(err), is_error = true }
      end
      local r = decode(out) or {}
      local ok = code == 0
      core.on_gate(state, mode, ok)
      local text = (ok and "green" or "red") .. " (gate " .. mode .. ")\n" .. core.tail(r.tail or out, 40)
      if r.unstamped then
        text = text .. "\nnot stamped: " .. r.unstamped
      end
      -- Red must carry its reason: the findings say why se check failed the gate.
      local errors = tonumber(r.check_errors) or 0
      if errors > 0 then
        text = text .. "\nse check: " .. errors .. " error(s)" .. core.check_findings_text(r.findings, 20)
        if tonumber(r.exit) == 0 then
          text = text .. "\nthe gate script itself passed; se check failed"
        end
      end
      return { llm_output = text, is_error = not ok }
    end,
  })

  maki.api.register_tool({
    name = "se_ref",
    description = "Look up the systems engineering reference for a topic or process (e.g. strr, ears, requirements-analysis). Returns the excerpt with page markers.",
    permission = "run",
    schema = {
      type = "object",
      properties = { topic = { type = "string", description = "Topic key", required = true } },
    },
    handler = function(input)
      local code, out, err = se({ "ref", input.topic, "--json" })
      if not code then
        return { llm_output = "error: cannot run se: " .. tostring(err), is_error = true }
      end
      local r = decode(out) or {}
      if code ~= 0 then
        return { llm_output = "error: " .. tostring(r.error or out), is_error = true }
      end
      return { llm_output = core.tail(r.text or "", 400) }
    end,
  })

  maki.api.register_tool({
    name = "se_ask",
    description = "Raise or list questions, routed per system of interest to the owner or to agents.",
    permission = "run",
    schema = {
      type = "object",
      properties = {
        args = { type = "array", items = { type = "string" }, description = "Arguments to `se question`", required = true },
      },
    },
    handler = function(input)
      local args = { "question" }
      for _, a in ipairs(input.args or {}) do
        args[#args + 1] = a
      end
      local code, out, err = se(args)
      if not code then
        return { llm_output = "error: cannot run se: " .. tostring(err), is_error = true }
      end
      return { llm_output = core.tail(out, 100), is_error = code ~= 0 }
    end,
  })

  maki.api.register_tool({
    name = "se_review",
    description = "Run or record the independent review at a Project Plan gate via `se review`.",
    permission = "run",
    schema = {
      type = "object",
      properties = {
        args = { type = "array", items = { type = "string" }, description = "Arguments to `se review`", required = true },
      },
    },
    handler = function(input)
      local args = { "review" }
      for _, a in ipairs(input.args or {}) do
        args[#args + 1] = a
      end
      local code, out, err = se(args)
      if not code then
        return { llm_output = "error: cannot run se: " .. tostring(err), is_error = true }
      end
      return { llm_output = core.tail(out, 100), is_error = code ~= 0 }
    end,
  })
end

local function register_guards()
  maki.api.set_slot("tool.*.input", function(prev, input, ctx)
    local a = action()
    if a and core.is_write(ctx.tool) then
      local path = core.path_of(input)
      if path then
        local code, out = se({ "allowed", "--run", a.run_id, path, "--json" })
        if code ~= 0 then
          local r = decode(out) or {}
          return nil, r.reason or "write refused by se"
        end
        core.on_write(state)
      end
    end
    return prev(input, ctx)
  end)

  maki.api.set_slot("agent.stop", function(prev, stop, ctx)
    local a = action()
    local msg = a and core.stop_message(state, a.goal)
    if msg then
      stop.continue = (stop.continue and stop.continue .. "\n" or "") .. msg
    end
    return prev(stop, ctx)
  end)
end

local function register_commands()
  maki.api.register_command({
    name = "/se",
    description = "se: `/se run [TSK-n]` runs tasks headless; `/se status` shows status",
    nargs = "*",
    handler = function(opts)
      local sub = opts.fargs[1] or "status"
      local args
      if sub == "run" then
        args = { "run", "--harness", "maki" }
        if opts.fargs[2] then
          args[#args + 1] = "--task"
          args[#args + 1] = opts.fargs[2]
        end
      elseif sub == "status" then
        args = { "status" }
      else
        maki.notify("usage: /se run [TSK-n] | /se status", "warn")
        return
      end
      maki.fn.jobstart(core.argv(BIN, args), {
        scope = "plugin",
        tail = 50,
        on_exit = function(id, code)
          local res = maki.fn.jobwait(id, 1000)
          local text = res and core.tail((res.stdout or "") .. (res.stderr or ""), 1) or ""
          maki.notify("se " .. sub .. " exited " .. tostring(code) .. ": " .. text, code == 0 and "info" or "warn")
        end,
      })
      maki.notify("se " .. sub .. " started")
    end,
  })
end

function M.setup()
  register_tools()
  register_guards()
  register_commands()
end

return M
