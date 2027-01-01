-- Compare against a fixed baseline. Only current source is read from the
-- editor buffer; deleted rows and line numbers are outputs of the projection.
local api = vim.api

local function baseline_lines(text)
  local lines = vim.split(text, '\n', { plain = true })
  -- Only CRs followed by LF are terminators. Keep any other CR in the text.
  for index = 1, #lines - 1 do lines[index] = lines[index]:gsub('\r$', '') end
  if lines[#lines] == '' then table.remove(lines) end
  return lines
end

local function current_text(buffer)
  local lines = api.nvim_buf_get_lines(buffer, 0, -1, false)
  -- Neovim keeps a placeholder row even for a file with zero bytes.
  if #lines == 1 and lines[1] == '' and DomainLens.empty_source() then
    return '', 0
  end
  local options = vim.bo[buffer]
  local ending = options.fileformat == 'dos' and '\r\n' or '\n'
  return table.concat(lines, ending) .. (options.endofline and ending or ''), #lines
end

local function map_rows(hunks, count)
  local result = { old_numbers = {}, inserted = {}, removed = {}, count = count }
  local new, old = 1, 1
  local function keep_until(stop)
    while new < stop do
      result.old_numbers[new], new, old = old, new + 1, old + 1
    end
  end
  for _, hunk in ipairs(hunks) do
    local old_start, old_count, new_start, new_count = unpack(hunk)
    -- For a zero-length side, xdiff numbers the line before the change.
    local row = new_count == 0 and new_start or new_start - 1
    keep_until(row + 1)
    if old_count > 0 then
      result.removed[#result.removed + 1] = { row = row, first = old_start, count = old_count }
    end
    if new_count > 0 then
      result.inserted[#result.inserted + 1] = { first = new_start, count = new_count }
    end
    new, old = new + new_count, old + old_count
  end
  keep_until(count + 1)
  return result
end

function DomainLens.fixed_baseline(text)
  local lines = baseline_lines(text)
  local diff = vim.text and vim.text.diff or vim.diff
  return {
    lines = lines,
    project = function(buffer)
      local current, count = current_text(buffer)
      local hunks = diff(text, current, { result_type = 'indices', algorithm = 'histogram' })
      return map_rows(hunks, count)
    end,
  }
end
