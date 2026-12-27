local a = - -- comment
	b
local a = -
-- comment
b
local a = -(
	-- comment
	b
)
local a = not --[[ comment ]] b
foo(# -- comment
	b, c)
if not -- comment
	(a or b) then
	c()
end
if a and not -- comment
	b then
	c()
end
