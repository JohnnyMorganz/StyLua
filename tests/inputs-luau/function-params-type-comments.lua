-- single-line comments between a type and its comma must not comment out the comma
local function foo(
	a: number -- first
	, b: { c: string } -- second
	, d: string? --[[ third ]]
	, ...: any -- last
): number
	return a
end

local function bar( -- after opening parenthesis
	a: number, b: string): number
	return a
end
