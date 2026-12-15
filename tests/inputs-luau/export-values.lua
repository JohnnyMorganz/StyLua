export   local   x=1
export local a: number, b = 1, 2
export local uninitialized
export local typedUninitialized: string
export local c, d = call()
export const y = 2
export const z: string = "hi"
export const p: number, q = 1, 2

export function f(a, b) return a + b end
export function empty() end
export function typed<T>(value: T, ...: number): (T, number)
	return value, select("#", ...)
end
@native export function g() end
@checked @native export function h() print("h") end
@native
export function i() end

export type T = number
export type function F(ty)
	return ty
end

export const nestedConst = { a = 1, b = 2 }
export function nestedFunction() return nestedConst end

-- long lines, only the exported version exceeds the column width
local longVariableNameNumberOne = someFunctionCall(argumentNumberOne, argumentNumberTwo, argumentNumberThree, fou)
export local longVariableNameNumberOne = someFunctionCall(argumentNumberOne, argumentNumberTwo, argumentNumberThree, fou)
const longVariableNameNumberTwo = someFunctionCall(argumentNumberOne, argumentNumberTwo, argumentNumberThree, fou)
export const longVariableNameNumberTwo = someFunctionCall(argumentNumberOne, argumentNumberTwo, argumentNumberThree, fou)
local longString: string = "this is a very long string that might cause the line to exceed the column width limit!!!!!"
export local longString: string = "this is a very long string that might cause the line to exceed the column width limit!!!!!"
const longCondition: boolean? = someCondition and someOtherCondition or someFallbackValue or anotherFallbackValue or nil
export const longCondition: boolean? = someCondition and someOtherCondition or someFallbackValue or anotherFallbackValue or nil
local tbl = { firstField = 1, secondField = 2, thirdField = 3, fourthField = 4, fifthField = 5, sixthField = 6666666 }
export local tbl = { firstField = 1, secondField = 2, thirdField = 3, fourthField = 4, fifthField = 5, sixthField = 6666666 }
local function longFunctionName(parameterOne: string, parameterTwo: number, parameterThree: boolean, four: numberss) end
export function longFunctionName(parameterOne: string, parameterTwo: number, parameterThree: boolean, four: numberss) end
export function longFunctionName2(parameterOne: string, parameterTwo: number, parameterThree: boolean, four: number, five: number) end
export function callback() return someFunction(function() return 1 end) end

-- comments
-- leading comment
export local commented = 1 -- trailing comment
export --[[ inline ]] local inlineCommented = 1
export -- single line comment
local singleLineCommented = 1
export const constCommented = 1 -- trailing
export --[[ inline ]] const inlineConst = 1
export -- comment
const singleLineConst = 1
--[[ block ]] export function blockCommented() end
export --[[ inline ]] function inlineFunction() end
export -- comment
function singleLineFunction() end
-- before attribute
@native -- after attribute
export function attributeCommented() end
export local hangingEquals -- comment
= 1

-- semicolons
export local semi = f;
(g)()
export const semiConst = f;
(g)()
export local noSemi = 1;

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
