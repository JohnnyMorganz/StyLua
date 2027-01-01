export local x = 1
export local a: number, b = 1, 2
export local uninitialized
export local c, d = call()
export const y = 2
export const z: string = "hi"
export const p: number, q = 1, 2
export function f(a, b) return a + b end
export function typed<T>(value: T): T
	return value
end
@native export function g() end
@checked @native export function h() end
@native
export function i() end

export type T = number
export type function F(ty)
	return ty
end

do
	export type Nested = string
end

-- `export` is a contextual keyword
local export = 1
export = 1
export += 1
export.x = 1
export["y"] = 2
export, other = 1, 2
export(1)
export:method()
export "string"
export { 1 }
