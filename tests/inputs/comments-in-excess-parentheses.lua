local x = ( -- comment
	a
)
local y = (--[[ comment ]] a) + b
local z = a or (
	-- comment
	b
)
if ( --[[ comment ]] a or b) then
	c()
elseif (
	-- one
	a -- two
	-- three
) then
	c()
end
while ( -- comment
	a) do
	c()
end
repeat
	c()
until (a --[[ comment ]])
foo((--[[ comment ]] a), b)
local t = {
	(a -- one
	),
	k = (b -- two
	),
	(
		-- three
		c),
}
return ( -- comment
	a
), b
