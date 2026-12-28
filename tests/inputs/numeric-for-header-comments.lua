for i = 1, -- first
	2, -- last
	3 -- step
do
	call()
end

for i = 1 -- first
	, 2 -- last
	, 3
do
	call()
end

for i = -- start
	1, 2 do
	call()
end

for i -- index
	= 1, 2 do
	call()
end

for -- before index
	i = 1, 2 do
	call()
end

for i = 1,
	-- on its own line
	-- and another
	2 do
	call()
end

for i = 1, -- after comma
	-- on its own line
	#list do
	call()
end

do
	for i = #list, -- walk backwards
		1, -1 do
		call()
	end
end
