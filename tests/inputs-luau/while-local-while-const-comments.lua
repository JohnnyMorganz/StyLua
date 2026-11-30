while -- note
	local x = f() do
	print(x)
end

while local x = -- why
	getValue() do
	print(x)
end

while local x --[[ inline ]] = getValue() do
	print(x)
end

while local x = getValue()
-- before do
do
	print(x)
end

while -- note
	const x = f() do
	print(x)
end

while const x = -- why
	getValue() do
	print(x)
end
