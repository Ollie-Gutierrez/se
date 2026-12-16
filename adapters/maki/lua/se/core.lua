-- Pure helpers for the se maki adapter: no maki API calls, unit-tested with LuaUnit.
local M = {}

-- Tools that write a file named by their `path` argument.
M.WRITE_TOOLS = { write = true, edit = true, multiedit = true, edit_lines = true, insert_lines = true }

function M.is_write(tool)
  return M.WRITE_TOOLS[tool] == true
end

function M.path_of(input)
  if type(input) ~= "table" then
    return nil
  end
  local p = input.path or input.file_path
  if type(p) == "string" and p ~= "" then
    return p
  end
  return nil
end

function M.argv(bin, args)
  local argv = { bin }
  for _, a in ipairs(args) do
    argv[#argv + 1] = a
  end
  return argv
end

-- Last `n` lines of `text`.
function M.tail(text, n)
  local lines = {}
  for line in (text or ""):gmatch("[^\n]*") do
    lines[#lines + 1] = line
  end
  while #lines > 0 and lines[#lines] == "" do
    lines[#lines] = nil
  end
  local first = math.max(1, #lines - n + 1)
  return table.concat(lines, "\n", first, #lines)
end

-- Session state the stop rule needs: whether files changed since the last green full gate.
function M.new_state()
  return { dirty = false, green = false }
end

function M.on_write(state)
  state.dirty = true
  state.green = false
end

function M.on_gate(state, mode, ok)
  if mode == "full" then
    state.green = ok
    if ok then
      state.dirty = false
    end
  end
end

-- Text to continue with when the session tries to stop before its goal is met, or nil.
function M.stop_message(state, goal)
  if goal == nil or goal == false then
    return nil
  end
  if state.green and not state.dirty then
    return nil
  end
  local cmd = type(goal.command) == "table" and table.concat(goal.command, " ") or "se gate full"
  return "Your goal is `" .. cmd .. "` green and it is not confirmed yet. "
    .. "Call se_gate with mode full, fix what fails, and only finish when it is green."
end

return M
