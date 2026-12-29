-- Opens a page of the movie app and asks for what an editor asks. Run it in this repository:
--   nvim --headless --clean -u editors/neovim/rsx.lua -l editors/neovim/check.lua
local failed = false
local function check(name, pass, detail)
  failed = failed or not pass
  io.write((pass and 'PASS  ' or 'FAIL  ') .. name .. (pass and '' or '  (' .. vim.inspect(detail) .. ')') .. '\n')
end

vim.cmd.edit('examples/movies/resources/rsx/pages.rsx')
local buffer = vim.api.nvim_get_current_buf()
check('the file is known', vim.bo.filetype == 'rsx', vim.bo.filetype)
local client
vim.wait(10000, function()
  client = vim.lsp.get_clients({ bufnr = buffer, name = 'inertia_rsc' })[1]
  return client ~= nil and client.initialized
end)
check('the server starts, for the app', client ~= nil and vim.fs.basename(client.root_dir) == 'movies', client and client.root_dir)
if client == nil then os.exit(1) end

--- Where the cursor would be, right after `text`.
local function after(text)
  for number, line in ipairs(vim.api.nvim_buf_get_lines(buffer, 0, -1, true)) do
    local _, column = line:find(text, 1, true)
    if column then return { textDocument = vim.lsp.util.make_text_document_params(buffer), position = { line = number - 1, character = column } } end
  end
  error('there is no ' .. text)
end
local function ask(method, params)
  local answer = client:request_sync(method, params, 10000, buffer)
  return answer and answer.result
end

local items = ask('textDocument/completion', after('<Similar '))
local labels = vim.tbl_map(function(item) return item.label end, items and (items.items or items) or {})
check('it completes the props of a client component', vim.tbl_contains(labels, 'movies'), labels)
local place = ask('textDocument/definition', after('<Simil'))
place = place and (place[1] or place)
local file = place and (place.uri or place.targetUri)
check('it jumps to the file of a component', file ~= nil and vim.endswith(file, 'Similar.tsx'), place)
local before = vim.api.nvim_buf_get_lines(buffer, 0, -1, true)
vim.api.nvim_buf_set_lines(buffer, 0, 0, true, { '', '' })
vim.lsp.buf.format({ bufnr = buffer, timeout_ms = 10000 })
check('it formats', vim.deep_equal(before, vim.api.nvim_buf_get_lines(buffer, 0, -1, true)), 'the two empty lines are still there')
client:stop(true)
os.exit(failed and 1 or 0)
