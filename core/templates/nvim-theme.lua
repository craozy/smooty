-- Adaptada de cómo Omarchy arma el tema de aether.nvim
-- (github.com/basecamp/omarchy, default/themed/neovim.lua.tpl).
-- Smooty la llena con la paleta y la vuelve a escribir en cada cambio.
--
-- MIT License
--
-- Copyright (c) David Heinemeier Hansson
--
-- Permission is hereby granted, free of charge, to any person obtaining
-- a copy of this software and associated documentation files (the
-- "Software"), to deal in the Software without restriction, including
-- without limitation the rights to use, copy, modify, merge, publish,
-- distribute, sublicense, and/or sell copies of the Software, and to
-- permit persons to whom the Software is furnished to do so, subject to
-- the following conditions:
--
-- The above copyright notice and this permission notice shall be
-- included in all copies or substantial portions of the Software.
--
-- THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
-- EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
-- MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
-- NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE
-- LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
-- OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION
-- WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

return {
  {
    "bjarneo/aether.nvim",
    branch = "v3",
    name = "aether",
    priority = 1000,
    opts = {
      colors = {
        bg = "{{colors.surface.default.hex}}",
        dark_bg = "{{colors.surface_container_low.default.hex}}",
        darker_bg = "{{colors.surface_container_lowest.default.hex}}",
        lighter_bg = "{{colors.surface_container_high.default.hex}}",

        fg = "{{colors.on_surface.default.hex}}",
        dark_fg = "{{colors.on_surface_variant.default.hex}}",
        light_fg = "{{colors.on_surface.default.hex}}",
        bright_fg = "{{colors.on_surface.default.hex}}",
        muted = "{{colors.outline.default.hex}}",

        red = "{{colors.error.default.hex}}",
        yellow = "{{colors.tertiary.default.hex}}",
        orange = "{{colors.tertiary.default.hex}}",
        green = "{{colors.secondary.default.hex}}",
        cyan = "{{colors.secondary.default.hex}}",
        blue = "{{colors.primary.default.hex}}",
        purple = "{{colors.primary.default.hex}}",
        brown = "{{colors.outline.default.hex}}",

        bright_red = "{{colors.error.default.hex}}",
        bright_yellow = "{{colors.tertiary.default.hex}}",
        bright_green = "{{colors.secondary.default.hex}}",
        bright_cyan = "{{colors.secondary.default.hex}}",
        bright_blue = "{{colors.primary.default.hex}}",
        bright_purple = "{{colors.primary.default.hex}}",

        accent = "{{colors.primary.default.hex}}",
        cursor = "{{colors.on_surface.default.hex}}",
        foreground = "{{colors.on_surface.default.hex}}",
        background = "{{colors.surface.default.hex}}",
        selection = "{{colors.surface_container_highest.default.hex}}",
        selection_foreground = "{{colors.on_surface.default.hex}}",
        selection_background = "{{colors.surface_container_highest.default.hex}}",
      },
    },
  },
  {
    "LazyVim/LazyVim",
    opts = {
      colorscheme = "aether",
    },
  },
}
