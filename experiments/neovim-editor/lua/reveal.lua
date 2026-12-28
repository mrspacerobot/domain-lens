-- Bringing deleted lines into view where Neovim does not: before the first and
-- after the last line, after a jump, and in blocks taller than the window.
local api = vim.api
local View = DomainLens
local buffer = View.buffer

local pages = View.pages
local revealed_line

-- Shows the lines deleted before the first line, which Neovim leaves out of
-- view, while the cursor's line stays on screen below them.
function View.reveal_start()
  local view = vim.fn.winsaveview()
  local above = View.above_count[1] or 0
  if view.topline == 1 and view.lnum + above <= api.nvim_win_get_height(0) then
    vim.fn.winrestview({ topfill = above })
  end
end

-- Neovim may jump to a line with only part of the block above it in view.
local function reveal_above(view, height)
  local above = math.min(View.above_count[view.lnum] or 0, height - 1)
  if view.topline == view.lnum and view.topfill < above then
    vim.fn.winrestview({ topfill = above })
  end
end

-- Scrolls until what was deleted after the last line is on screen.
local function reveal_end(view, height)
  local top = math.max(view.topline, view.lnum - height + 1)
  local function rows() return api.nvim_win_text_height(0, { start_row = top - 1 }).all end
  while top < view.lnum and rows() > height do top = top + 1 end
  if top > view.topline then vim.fn.winrestview({ topline = top, topfill = 0 }) end
end

-- Only when the cursor reaches another line, so scrolling is left alone.
local function reveal()
  -- Brings the view up to date with the cursor.
  vim.fn.winline()
  local view = vim.fn.winsaveview()
  if view.lnum == revealed_line then return end
  revealed_line = view.lnum
  local height, count = api.nvim_win_get_height(0), api.nvim_buf_line_count(buffer)
  reveal_above(view, height)
  local trails = #(View.filler[count] or {}) > (View.above_count[count] or 0)
  if view.lnum == count and trails then reveal_end(view, height) end
  View.reveal_start()
end

-- The deleted block at or below the cursor, else the last one.
local function nearest_block()
  local cursor = api.nvim_win_get_cursor(0)[1] - 1
  for _, block in ipairs(View.blocks) do
    if block.row >= cursor then return block end
  end
  return View.blocks[#View.blocks]
end

function View.page(step)
  local block = nearest_block()
  if not block or block.count <= View.page_size() then return end
  local count = math.ceil(block.count / View.page_size())
  pages[block.first] = ((pages[block.first] or 0) + step) % count
  View.refresh()
  local count = api.nvim_buf_line_count(buffer)
  if block.row < count then
    api.nvim_win_set_cursor(0, { block.row + 1, 0 })
    local room = api.nvim_win_get_height(0) - 1
    local above = math.min(View.above_count[block.row + 1], room)
    vim.fn.winrestview({ topline = block.row + 1, topfill = above })
    revealed_line = block.row + 1
  else
    api.nvim_win_set_cursor(0, { count, 0 })
    reveal_end(vim.fn.winsaveview(), api.nvim_win_get_height(0))
  end
end

function View.map_paging()
  for key, step in pairs({ ['<F4>'] = 1, ['<S-F4>'] = -1 }) do
    vim.keymap.set({ 'n', 'x', 's' }, key, function() View.page(step) end)
    -- Through `<C-o>`, so that Insert mode notices the cursor moving.
    local insert = ('<C-o><Cmd>lua DomainLens.page(%d)<CR>'):format(step)
    vim.keymap.set('i', key, insert)
  end
end

local group = api.nvim_create_augroup('domain_lens_reveal', {})
api.nvim_create_autocmd({ 'CursorMoved', 'CursorMovedI' }, { group = group, callback = reveal })
View.map_paging()
View.reveal_start()
