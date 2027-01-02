-- single-line comments next to the parentheses must not comment out the code after them
local function foo( -- after opening parenthesis
	a, b)
	return a
end

function foo.bar:baz( -- no parameters
)
end

local callback = function(
	-- own line, no parameters
)
end

local function foo(a, b
	-- before closing parenthesis
)
	return a
end

call(function( -- in an argument
	...)
	return ...
end)

-- multi-line comments can stay on the same line
local function foo(--[[ self ]] a, b)
	return a
end

local function foo(--[[ unused ]])
	return 1
end
