-- Cuando Smooty reescribe plugins/theme.lua, aplica el tema sin reiniciar Neovim.
-- Basado en omarchy-theme-hotreload.lua de omarchy-nvim (MIT, ver LICENSE).

local function read(path)
  local file = io.open(path, "r")
  if not file then
    return nil
  end
  local text = file:read("*a")
  file:close()
  return text
end

local function apply(path)
  local ok, spec = pcall(dofile, path)
  if not ok or type(spec) ~= "table" then
    return
  end

  local theme, colorscheme
  for _, entry in ipairs(spec) do
    if entry[1] == "LazyVim/LazyVim" then
      colorscheme = entry.opts and entry.opts.colorscheme
    elseif entry[1] then
      theme = entry
    end
  end
  if not colorscheme then
    return
  end

  vim.cmd("highlight clear")
  vim.cmd("syntax reset")
  -- El esquema elige el fondo; uno claro lo cambia.
  vim.o.background = "dark"

  if theme then
    -- lazy no vuelve a llamar a setup() en un plugin ya cargado: se llama acá
    -- con las opciones nuevas.
    local name = theme.name or theme[1]:match("[^/]+$")
    require("lazy").load({ plugins = { name } })
    local loaded, plugin = pcall(require, theme.main or (name:gsub("%.nvim$", "")))
    if loaded and type(plugin) == "table" and plugin.setup then
      plugin.setup(theme.opts or {})
    end
  end

  pcall(vim.cmd.colorscheme, colorscheme)
  vim.cmd("redraw!")
end

local function watch()
  -- Se guardan en una global: así no los cierra el recolector ni se vigila dos veces.
  if _G.smooty_theme_watch then
    return
  end
  local dir = vim.fn.stdpath("config") .. "/lua/plugins"
  local path = dir .. "/theme.lua"
  local last = read(path)
  local event = assert(vim.uv.new_fs_event())
  local timer = assert(vim.uv.new_timer())
  _G.smooty_theme_watch = { event, timer }

  -- Se vigila la carpeta: Smooty reemplaza el archivo con un rename y un
  -- vigilante puesto en el archivo se quedaría con el viejo.
  event:start(dir, {}, function(_, filename)
    if filename and filename ~= "theme.lua" then
      return
    end
    timer:start(100, 0, vim.schedule_wrap(function()
      local text = read(path)
      if text and text ~= last then
        last = text
        apply(path)
      end
    end))
  end)
end

return {
  {
    name = "theme-hotreload",
    dir = vim.fn.stdpath("config"),
    lazy = false,
    priority = 1000,
    config = watch,
  },
}
