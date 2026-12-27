use stylua_lib::{format_code, Config, OutputVerification, SpaceAfterFunctionNames};

fn format(input: &str, space_after_function_names: SpaceAfterFunctionNames) -> String {
    format_code(
        input,
        Config {
            space_after_function_names,
            ..Config::default()
        },
        None,
        OutputVerification::None,
    )
    .unwrap()
}

const STARTINGCODE: &str = r###"
local foo = function() end
local function bar () end
function baz() end
a = {}
function a:b  () end
function a.c   () end
function qiz () return function () end end
foo()
bar ()
baz()
a:b  ()
a.c   ()
qiz()()
"###;

#[test]
fn test_never_space_after_function_names() {
    insta::assert_snapshot!(
        format(STARTINGCODE,
            SpaceAfterFunctionNames::Never
        ),
        @r###"
local foo = function() end
local function bar() end
function baz() end
a = {}
function a:b() end
function a.c() end
function qiz()
	return function() end
end
foo()
bar()
baz()
a:b()
a.c()
qiz()()
    "###
    );
}

#[test]
fn test_space_after_function_definitions() {
    insta::assert_snapshot!(
        format(STARTINGCODE,
            SpaceAfterFunctionNames::Definitions
        ),
        @r###"
local foo = function () end
local function bar () end
function baz () end
a = {}
function a:b () end
function a.c () end
function qiz ()
	return function () end
end
foo()
bar()
baz()
a:b()
a.c()
qiz()()
    "###
    );
}

#[test]
fn test_space_after_function_calls() {
    insta::assert_snapshot!(
        format(STARTINGCODE,
            SpaceAfterFunctionNames::Calls
        ),
        @r###"
local foo = function() end
local function bar() end
function baz() end
a = {}
function a:b() end
function a.c() end
function qiz()
	return function() end
end
foo ()
bar ()
baz ()
a:b ()
a.c ()
qiz () ()
    "###
    );
}

#[test]
fn test_always_space_after_function_names() {
    insta::assert_snapshot!(
        format(STARTINGCODE,
            SpaceAfterFunctionNames::Always
        ),
        @r###"
local foo = function () end
local function bar () end
function baz () end
a = {}
function a:b () end
function a.c () end
function qiz ()
	return function () end
end
foo ()
bar ()
baz ()
a:b ()
a.c ()
qiz () ()
    "###
    );
}

#[test]
fn test_space_after_anonymous_functions() {
    insta::assert_snapshot!(
        format(STARTINGCODE,
            SpaceAfterFunctionNames::Anonymous
        ),
        @r###"
local foo = function () end
local function bar() end
function baz() end
a = {}
function a:b() end
function a.c() end
function qiz()
	return function () end
end
foo()
bar()
baz()
a:b()
a.c()
qiz()()
    "###
    );
}

#[test]
fn test_space_after_anonymous_functions_in_expressions() {
    let output = format(
        r###"
pcall(function() print("test") end)
object:hello(function(x) return function(y) return x + y end end)
local t = { a = function() end, ["b"] = function() end, function() end }
(function() end)()
local commented = function --[[ keyword ]] (x) -- body
return x end
local multiline = function(first, -- first
second) end
"###,
        SpaceAfterFunctionNames::Anonymous,
    );

    insta::assert_snapshot!(output, @r###"
pcall(function ()
	print("test")
end)
object:hello(function (x)
	return function (y)
		return x + y
	end
end)
local t = { a = function () end, ["b"] = function () end, function () end }
(function () end)()
local commented = function --[[ keyword ]] (x) -- body
	return x
end
local multiline = function (
	first, -- first
	second
)
end
    "###);

    // Formatting the output again should not change it
    assert_eq!(output, format(&output, SpaceAfterFunctionNames::Anonymous));
}

#[test]
#[cfg(feature = "luau")]
fn test_space_after_anonymous_functions_luau() {
    insta::assert_snapshot!(
        format(r###"
local add = function(a: number, b: number): number return a + b end
local identity = function<T>(x: T): T return x end
const callback = @native function() end
const function named<T>(x: T): T return x end
type function typed(ty) return ty end
"###,
            SpaceAfterFunctionNames::Anonymous
        ),
        @r###"
local add = function (a: number, b: number): number
	return a + b
end
local identity = function <T>(x: T): T
	return x
end
const callback = @native function () end
const function named<T>(x: T): T
	return x
end
type function typed(ty)
	return ty
end
    "###
    );
}
