export local x = 1
local f = function()
	return x
end
export function g()
	if x then
		return 1
	end
	return function()
		return 2
	end
end
local function h()
	return
end
export type function Id(ty)
	return ty
end
