-- Errors, completion and jumps in .rsx files, for Neovim 0.12. Copy it to `plugin/` in your configuration.
vim.filetype.add({ extension = { rsx = 'rsx' } })
-- The colours of Rust, when its parser and queries are installed, for example by nvim-treesitter. The markup has none of its own.
vim.treesitter.language.register('rust', 'rsx')
vim.api.nvim_create_autocmd('FileType', { pattern = 'rsx', callback = function(event) pcall(vim.treesitter.start, event.buf, 'rust') end })

vim.lsp.config('inertia_rsc', {
  -- In the folder of the app, wherever Neovim was started. `--no`: never the package of a stranger from the registry.
  cmd = function(dispatchers, config)
    return vim.lsp.rpc.start({ 'npx', '--no', 'inertia-rsc', 'lsp' }, dispatchers, { cwd = config.root_dir })
  end,
  filetypes = { 'rsx' },
  -- The app, also when it is in a folder of a larger repository.
  root_markers = { 'build.rs' },
  workspace_required = true,
})
vim.lsp.enable('inertia_rsc')
