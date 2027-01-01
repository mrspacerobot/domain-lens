-- Read-only annotations over the buffer: deleted baseline lines and one flag as
-- virtual lines, added lines marked, old and new numbers in the status column.
-- None of this is buffer text, so no editing command can reach it.
local options = ...
local api = vim.api
local View = DomainLens
local buffer = View.buffer

local marks = api.nvim_create_namespace('domain_lens_view')
local anchors = api.nvim_create_namespace('domain_lens_anchor')
local flag_anchor
if options.flag.text ~= '' and options.flag.row < api.nvim_buf_line_count(buffer) then
  flag_anchor = api.nvim_buf_set_extmark(buffer, anchors, options.flag.row, 0, {})
end

local old_numbers, added = {}, {}
-- Number of virtual rows above each current line.
local above_count = {}
-- Blocks of deleted lines by the row they precede; `pages` for tall ones.
local blocks, pages = {}, {}
View.pages = pages
local digits = 1
local gutter_width

local function split_baseline()
  local lines = vim.split(options.baseline, '\n', { plain = true })
  if lines[#lines] == '' then table.remove(lines) end
  for index, line in ipairs(lines) do lines[index] = line:gsub('\r$', '') end
  return lines
end

local baseline_lines = split_baseline()

local function current_text()
  local lines = api.nvim_buf_get_lines(buffer, 0, -1, false)
  local blank = #lines == 1 and lines[1] == ''
  if blank and (options.blank_is_empty or vim.fn.wordcount().bytes == 0) then return '' end
  local ending = vim.bo[buffer].fileformat == 'dos' and '\r\n' or '\n'
  local last = vim.bo[buffer].endofline and ending or ''
  return table.concat(lines, ending) .. last
end

local function compare()
  local diff = vim.text and vim.text.diff or vim.diff
  return diff(options.baseline, current_text(), { result_type = 'indices', algorithm = 'histogram' })
end

local function number(value) return string.format('%' .. digits .. 's', value or '') end

local function gutter_text(old, new, sign, group)
  return string.format('%%#DLNumber#%s %s %%#%s#%s %%*', number(old), number(new), group, sign)
end

local function number_lines(hunks, count)
  old_numbers, added = {}, {}
  local new, old = 1, 1
  local function unchanged_until(stop)
    while new < stop do
      old_numbers[new], new, old = old, new + 1, old + 1
    end
  end
  for _, hunk in ipairs(hunks) do
    local old_count, new_start, new_count = hunk[2], hunk[3], hunk[4]
    unchanged_until(new_count == 0 and new_start + 1 or new_start)
    for line = new, new + new_count - 1 do added[line] = true end
    new, old = new + new_count, old + old_count
  end
  unchanged_until(count + 1)
end

-- Neovim never draws a virtual line more than a window's height above its
-- line, so a taller block is shown one page at a time.
function View.page_size()
  return math.max(api.nvim_win_get_height(0) - 2, 1)
end

local function deleted_rows(block)
  local size, total = View.page_size(), block.count
  local first, last, rows = 1, total, {}
  if total > size then
    local page = (pages[block.first] or 0) % math.ceil(total / size)
    first, last = page * size + 1, math.min((page + 1) * size, total)
    local note = string.format('… deleted lines %d-%d of %d: F4 next, Shift+F4 back',
      first, last, total)
    rows[1] = { text = note, group = 'DLNote', sign = '-', sign_group = 'DLRemovedSign' }
  end
  for index = first, last do
    local old = block.first + index - 1
    rows[#rows + 1] = { text = baseline_lines[old] or '', group = 'DLRemoved',
      old = old, sign = '-', sign_group = 'DLRemovedSign' }
  end
  return rows
end

-- One mark per place: marks sharing a position have no useful order.
local function show_rows(row, rows, above)
  if #rows == 0 then return end
  local lines = {}
  for index, item in ipairs(rows) do
    -- The row carries its own number because v:virtnum order differs between
    -- Neovim releases and can overlap for virtual rows above and below a line.
    lines[index] = {
      { number(item.old) .. ' ' .. number(nil) .. ' ', 'DLNumber' },
      { item.sign .. ' ', item.sign_group },
      { item.text, item.group },
    }
  end
  api.nvim_buf_set_extmark(buffer, marks, row, 0, {
    virt_lines = lines, virt_lines_above = above, virt_lines_leftcol = true,
    virt_lines_overflow = 'scroll',
  })
end

local function find_blocks(hunks)
  blocks = {}
  for _, hunk in ipairs(hunks) do
    local old_start, old_count, new_start, new_count = unpack(hunk)
    if old_count > 0 then
      local row = new_count == 0 and new_start or new_start - 1
      blocks[#blocks + 1] = { row = row, first = old_start, count = old_count }
    end
  end
end

local function mark_added(hunks)
  for _, hunk in ipairs(hunks) do
    local start, count = hunk[3], hunk[4]
    if count > 0 then
      api.nvim_buf_set_extmark(buffer, marks, start - 1, 0,
        { end_row = start + count - 2, line_hl_group = 'DLAdded' })
    end
  end
end

local function flag_row()
  if not flag_anchor then return nil end
  local row = api.nvim_buf_get_extmark_by_id(buffer, anchors, flag_anchor, {})[1]
  return math.min(row, api.nvim_buf_line_count(buffer) - 1)
end

local function flag_item()
  return { text = options.flag.text, group = 'DLFlag', sign = '!', sign_group = 'DLFlag' }
end

-- Above a line come its deleted lines, then its flag. Lines deleted after the
-- last line go below it.
local function place_virtual_lines(count)
  local above, trailing = {}, nil
  above_count = {}
  for _, block in ipairs(blocks) do
    if block.row < count then
      above[block.row] = vim.list_extend(above[block.row] or {}, deleted_rows(block))
    else
      trailing = block
    end
  end
  local flag = flag_row()
  if flag then above[flag] = vim.list_extend(above[flag] or {}, { flag_item() }) end
  for row, rows in pairs(above) do
    show_rows(row, rows, true)
    above_count[row + 1] = #rows
  end
  if trailing then show_rows(count - 1, deleted_rows(trailing), false) end
  View.has_trailing_deletions = trailing ~= nil
end

function View.refresh()
  local count = api.nvim_buf_line_count(buffer)
  local hunks = compare()
  digits = #tostring(math.max(count, #baseline_lines))
  -- Two numbers and a sign, each followed by a space.
  local width = 2 * digits + 4
  if width ~= gutter_width then
    gutter_width = width
    vim.rpcnotify(options.channel, 'gutter', width)
  end
  api.nvim_buf_clear_namespace(buffer, marks, 0, -1)
  number_lines(hunks, count)
  find_blocks(hunks)
  mark_added(hunks)
  place_virtual_lines(count)
  View.above_count, View.blocks = above_count, blocks
  -- Not yet defined while the first view is being built.
  if View.reveal_start then View.reveal_start() end
end

function View.gutter(line, virtual)
  if virtual ~= 0 then return gutter_text(nil, nil, ' ', 'DLNumber') end
  local sign, group = ' ', 'DLNumber'
  if added[line] then sign, group = '+', 'DLAddedSign' end
  return gutter_text(old_numbers[line], line, sign, group)
end

local function highlights()
  local colors = options.colors
  local set = function(group, spec) api.nvim_set_hl(0, group, spec) end
  vim.o.termguicolors = true
  set('Normal', { fg = colors.text, bg = colors.background })
  set('Visual', { bg = colors.selected })
  set('NonText', { fg = colors.muted })
  set('DLNumber', { fg = colors.muted })
  set('DLNote', { fg = colors.muted, bg = colors.removed })
  set('DLRemoved', { fg = colors.text, bg = colors.removed })
  set('DLRemovedSign', { fg = colors.orange, bold = true })
  set('DLAdded', { bg = colors.added })
  set('DLAddedSign', { fg = colors.mint, bold = true })
  set('DLFlag', { fg = colors.orange, bold = true })
end

local function watch()
  local group = api.nvim_create_augroup('domain_lens_view', {})
  local function on(events, spec)
    spec.group = group
    api.nvim_create_autocmd(events, spec)
  end
  on({ 'TextChanged', 'TextChangedI', 'TextChangedP', 'WinResized', 'VimResized', 'BufReadPost' },
    { callback = View.refresh })
  on('OptionSet', { pattern = { 'fileformat', 'endofline' }, callback = View.refresh })
end

highlights()
vim.o.wrap, vim.o.sidescroll, vim.o.laststatus, vim.o.ruler = false, 1, 0, false
-- A closed fold would hide deleted lines and flags, so none is ever drawn closed.
vim.o.foldminlines = 999999
vim.o.statuscolumn = '%{%v:lua.DomainLens.gutter(v:lnum, v:virtnum)%}'
watch()
View.refresh()
