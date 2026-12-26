-- https://github.com/JohnnyMorganz/StyLua/issues/169
local function foo()
	local

	bar = "baz"
end

local
	x = 1

-- A single-line comment after `local` must not comment out the names
local -- comment
	y = 2

do
	local -- comment
		z
end

local
-- first
-- second
a, b = 1, 2

local -- trailing
-- leading
c = 3
