local out = {}
for _, mode in ipairs({ "n", "i", "v", "t" }) do
  for _, m in ipairs(vim.api.nvim_get_keymap(mode)) do
    local lhs = m.lhs or ""
    local desc = m.desc or ""
    if desc ~= "" and not lhs:find("<Plug>", 1, true) then
      table.insert(out, { mode = mode, lhs = lhs, desc = desc })
    end
  end
end
local path = os.getenv("KBX_OUT")
if path and path ~= "" then
  local f = assert(io.open(path, "w"))
  f:write(vim.json.encode(out))
  f:close()
end
