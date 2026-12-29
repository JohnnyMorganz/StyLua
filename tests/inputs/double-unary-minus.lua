local x = -(-foo)
local y = - -foo

local z1 = -(-foo) -- bar
local z2 = - -foo -- baz

-- Parentheses that are already there should not be doubled up
local c1 = -(-foo())
local c2 = - -foo()
local c3 = -((-foo()))
local c4 = -(-foo:bar()) -- bar
local c5 = -(-...)

-- Repeated unary minus that exceeds column width should not collapse into a comment (https://github.com/JohnnyMorganz/StyLua/issues/1075)
_ = (- - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - 5)