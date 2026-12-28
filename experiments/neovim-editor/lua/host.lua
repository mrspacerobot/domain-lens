-- Runs once inside the embedded Neovim. The host owns the file: this buffer has
-- a virtual name, no file behind it, and every write is handed to the host.
local options = ...
local api = vim.api
local DomainLens = {}
_G.DomainLens = DomainLens

local buffer = api.nvim_get_current_buf()
local saved = options.saved or options.current
DomainLens.buffer = buffer

local function say(message)
  api.nvim_echo({ { 'Domain Lens: ' .. message, 'WarningMsg' } }, true, {})
end

-- The system clipboard is never read or written.
local function private_clipboard()
  local store = { { '' }, 'v' }
  local function copy(lines, kind) store = { lines, kind } end
  local function paste() return store end
  vim.g.clipboard = {
    name = 'domain-lens',
    copy = { ['+'] = copy, ['*'] = copy },
    paste = { ['+'] = paste, ['*'] = paste },
  }
end

local function contain()
  local o = vim.o
  o.modeline, o.exrc, o.swapfile, o.undofile = false, false, false, false
  o.backup, o.writebackup, o.shadafile = false, false, 'NONE'
  -- `false` fails at once, so :!, :read !, filters and :terminal run nothing.
  o.shell = 'false'
  o.path, o.tags, o.hidden = '', '', true
  -- No "Press ENTER" or "-- More --" prompt can stop the pane.
  o.more, o.messagesopt = false, 'wait:0,history:200'
end

local function fill(document)
  local undo_levels = vim.bo[buffer].undolevels
  -- Loading must not be something that undo can take back.
  vim.bo[buffer].undolevels = -1
  api.nvim_buf_set_lines(buffer, 0, -1, false, document.empty and {} or document.lines)
  vim.bo[buffer].undolevels = undo_levels
  vim.bo[buffer].modified = false
end

local function apply_format(format)
  local bo = vim.bo[buffer]
  bo.fileformat, bo.endofline, bo.bomb = format.fileformat, format.eol, format.bomb
end

local function empty_source()
  if api.nvim_buf_line_count(buffer) ~= 1 then return false end
  if api.nvim_buf_get_lines(buffer, 0, 1, false)[1] ~= '' then return false end
  return not vim.bo[buffer].endofline or api.nvim_buf_call(buffer, vim.fn.wordcount).bytes == 0
end

DomainLens.empty_source = empty_source

local function format()
  local bo = vim.bo[buffer]
  return { fileformat = bo.fileformat, eol = bo.endofline, bomb = bo.bomb, empty = empty_source() }
end

local last_empty
local function notify_format()
  local state = format()
  last_empty = state.empty
  vim.rpcnotify(options.channel, 'format', state)
end

local function watch_empty()
  last_empty = empty_source()
  local function changed()
    local empty = empty_source()
    if empty ~= last_empty then
      notify_format()
    end
  end
  -- Tell the host about the placeholder transition before a queued quit or
  -- crash can leave it with the wrong byte count for a single blank row.
  api.nvim_buf_attach(buffer, false, { on_lines = changed, on_reload = changed })
end

local function reload()
  apply_format(saved)
  fill(saved)
  notify_format()
end

local function open_document()
  api.nvim_buf_set_name(buffer, options.name)
  local bo = vim.bo[buffer]
  bo.buftype, bo.bufhidden, bo.swapfile = 'acwrite', 'hide', false
  apply_format(options.current)
  bo.fixendofline = false
  fill(options.current)
  bo.modified = options.saved ~= nil
  vim.cmd('syntax enable')
  bo.filetype = vim.filetype.match({ filename = options.name }) or ''
end

local function save(event)
  if event.buf ~= buffer or event.match ~= options.name then
    return say('only the open file can be written')
  end
  local lines = api.nvim_buf_get_lines(buffer, 0, -1, false)
  local written = format()
  local failure = vim.rpcrequest(options.channel, 'save', lines, written)
  if failure ~= vim.NIL then
    return say('not saved: ' .. failure)
  end
  written.lines = lines
  saved = written
  vim.bo[buffer].modified = false
end

local function refuse_partial_write()
  say('only the whole open file can be written')
end

local function restore_layout()
  if vim.fn.getcmdwintype() ~= '' or not api.nvim_buf_is_valid(buffer) then
    return
  end
  api.nvim_win_set_buf(0, buffer)
  vim.cmd('silent! only!')
  vim.cmd('silent! tabonly!')
  for _, other in ipairs(api.nvim_list_bufs()) do
    if other ~= buffer then pcall(api.nvim_buf_delete, other, { force = true }) end
  end
  say('one file, one window')
end

local function lost()
  if vim.v.exiting == vim.NIL then
    vim.rpcnotify(options.channel, 'lost')
  end
end

local function guard()
  local group = api.nvim_create_augroup('domain_lens_host', {})
  local function on(events, spec)
    spec.group = group
    api.nvim_create_autocmd(events, spec)
  end
  on('BufWriteCmd', { pattern = '*', callback = save })
  on({ 'FileWriteCmd', 'FileAppendCmd' }, { pattern = '*', callback = refuse_partial_write })
  on('BufReadCmd', { pattern = options.name, callback = reload })
  on('BufFilePost', { callback = function()
    vim.schedule(function() pcall(api.nvim_buf_set_name, buffer, options.name) end)
  end })
  on({ 'BufEnter', 'WinNew', 'TabNew' }, { callback = function(event)
    if event.event ~= 'BufEnter' or event.buf ~= buffer then vim.schedule(restore_layout) end
  end })
  -- Not BufUnload: `:e!` unloads the buffer too.
  on({ 'BufDelete', 'BufWipeout' }, { buffer = buffer, callback = lost })
  on('OptionSet', { pattern = { 'fileformat', 'endofline', 'bomb' }, callback = notify_format })
end

-- These would open other files or start other programs.
local function disable_openers()
  for _, keys in ipairs({ 'gf', 'gF', 'gx', 'K' }) do
    vim.keymap.set({ 'n', 'x' }, keys, function() say(keys .. ' is turned off') end)
  end
end

private_clipboard()
contain()
open_document()
watch_empty()
guard()
disable_openers()
return buffer
