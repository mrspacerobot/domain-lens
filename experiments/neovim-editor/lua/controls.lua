-- Vim controls are Neovim's own. Standard controls are Neovim options and
-- mappings that keep it in Insert mode, or Select mode while text is selected.
local api = vim.api
local Controls = DomainLens

local select_all = '<Esc>gg0vG$<C-g>'
-- With nothing copied, pasting must not delete the selection.
local function paste_over_selection()
  if vim.fn.getreg('+') == '' then return '' end
  return '<C-g>"_c<C-r><C-o>+'
end

local standard_maps = {
  { 'i', '<C-v>', '<C-r><C-o>+' },
  { 'i', '<C-z>', '<Cmd>undo<CR>' },
  { 'i', '<C-y>', '<Cmd>redo<CR>' },
  -- Ends the undo step, so undo does not take back a whole typing session.
  { 'i', '<CR>', '<C-g>u<CR>' },
  { 'i', '<C-a>', select_all },
  -- Anything that may move the cursor goes through `<C-o>`. A `<Cmd>` mapping
  -- alone moves it behind Insert mode's back, and later typing cannot be undone.
  { 'i', '<C-Up>', '<C-o><C-y>' },
  { 'i', '<C-Down>', '<C-o><C-e>' },
  { 'i', '<PageDown>', '<C-o><Cmd>lua DomainLens.page_by(1)<CR>' },
  { 'i', '<PageUp>', '<C-o><Cmd>lua DomainLens.page_by(-1)<CR>' },
  { 's', '<C-a>', '<Esc>' .. select_all },
  { 's', '<C-c>', '<C-g>"+ygv<C-g>' },
  { 's', '<C-x>', '<C-g>"+c' },
  { 's', '<C-v>', paste_over_selection },
  { 's', '<BS>', '<C-g>"_c' },
  { 's', '<Del>', '<C-g>"_c' },
  { 's', '<C-z>', '<Esc><Cmd>undo<CR>' },
  { 's', '<C-y>', '<Esc><Cmd>redo<CR>' },
}
-- The host forwards only the keys standard editing defines. Of those, these
-- would leave Insert mode when nothing is selected.
local ignored = { '<C-c>', '<C-x>' }

local vim_options = {
  selectmode = '', keymodel = '', selection = 'inclusive', virtualedit = '',
  whichwrap = 'b,s', mousemodel = 'extend',
}
local standard_options = {
  selectmode = 'mouse,key', keymodel = 'startsel,stopsel', selection = 'exclusive',
  virtualedit = 'onemore', whichwrap = 'b,s,<,>,[,]', mousemodel = 'extend',
}

local standard = false

-- A selection shrunk back to nothing would still replace a character.
local function drop_empty_selection()
  local empty = vim.deep_equal(vim.fn.getpos('v'), vim.fn.getpos('.'))
  if standard and api.nvim_get_mode().mode == 's' and empty then
    api.nvim_feedkeys('\27', 'n', false)
  end
end

-- Neovim's page keys can leave the cursor a line behind where it was.
function Controls.page_by(direction)
  local key = direction > 0 and '\6' or '\2'  -- Ctrl+F and Ctrl+B
  local before = api.nvim_win_get_cursor(0)
  vim.cmd('normal! ' .. key)
  local after = api.nvim_win_get_cursor(0)
  if (after[1] - before[1]) * direction < 0 then api.nvim_win_set_cursor(0, before) end
end

local function each_standard_map(action)
  for _, map in ipairs(standard_maps) do action(map[1], map[2], map[3]) end
  for _, key in ipairs(ignored) do action('i', key, '<Nop>') end
end

local function set_options(options)
  for name, value in pairs(options) do vim.o[name] = value end
end

local function stay_inserting()
  vim.schedule(function()
    if standard and api.nvim_get_mode().mode == 'n' then vim.cmd('startinsert') end
  end)
end

function Controls.set(kind)
  local wanted = kind == 'standard'
  if wanted == standard then return end
  standard = wanted
  if standard then
    set_options(standard_options)
    each_standard_map(function(mode, key, to)
      vim.keymap.set(mode, key, to, { silent = true, expr = type(to) == 'function' })
    end)
    vim.cmd('startinsert')
  else
    each_standard_map(function(mode, key) pcall(vim.keymap.del, mode, key) end)
    set_options(vim_options)
    vim.cmd('stopinsert')
  end
end

set_options(vim_options)
vim.keymap.set({ 'n', 'i', 'x', 's' }, '<C-s>', '<Cmd>write<CR>')
api.nvim_create_autocmd('CursorMoved', { callback = function()
  vim.schedule(drop_empty_selection)
end })
api.nvim_create_autocmd('ModeChanged', { pattern = '*:n', callback = stay_inserting })
