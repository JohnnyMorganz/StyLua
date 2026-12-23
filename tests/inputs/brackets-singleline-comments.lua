local tbl = {
	[foo -- after key
	] = 1,
	[ -- before key
	foo] = 1,
	[
	-- above key
	foo
	-- below key
	] = 1,
	[ [[string]] -- after string key
	] = 1,
	[foo --[[ multiline comments stay inline ]]] = 1,
}

local x = (foo or bar -- after expression
).baz

local y = ( -- before expression
	foo or bar):baz();

(function() -- comments inside of the expression do not expand the parentheses
	call()
end)();

(function()
	call()
end -- after function
)()

do
	call(1, (foo or bar
	-- below expression
	).baz)
end

local z = tbl[
-- above index
foo]
