use stylua_lib::{
    format_code, BlockNewlineGaps, CollapseSimpleStatement, Config, LineEndings, LuaVersion,
    OutputVerification, SortRequiresConfig,
};

fn format(input: &str, syntax: LuaVersion) -> String {
    let config = Config {
        syntax,
        ..Config::default()
    };
    format_code(input, config, None, OutputVerification::None).unwrap()
}

#[test]
fn test_standard() {
    insta::glob!("inputs/*.lua", |path| {
        let contents = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(format(&contents, LuaVersion::Lua51));
    })
}

#[test]
fn test_full_moon_test_suite() {
    insta::glob!("inputs-full_moon/*.lua", |path| {
        let contents = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(format(&contents, LuaVersion::Lua51));
    })
}

#[test]
#[cfg(feature = "luau")]
fn test_luau() {
    insta::glob!("inputs-luau/*.lua", |path| {
        dbg!(path);
        let contents = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(format(&contents, LuaVersion::Luau));
    })
}

#[test]
#[cfg(feature = "luau")]
fn test_luau_full_moon() {
    insta::glob!("inputs-luau-full_moon/*.lua", |path| {
        let contents = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(format(&contents, LuaVersion::Luau));
    })
}

#[test]
#[cfg(feature = "lua52")]
fn test_lua52() {
    insta::glob!("inputs-lua52/*.lua", |path| {
        let contents = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(format(&contents, LuaVersion::Lua52));
    })
}

#[test]
#[cfg(feature = "lua53")]
fn test_lua53() {
    insta::glob!("inputs-lua53/*.lua", |path| {
        let contents = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(format(&contents, LuaVersion::Lua53));
    })
}

#[test]
#[cfg(feature = "lua54")]
fn test_lua54() {
    insta::glob!("inputs-lua54/*.lua", |path| {
        let contents = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(format(&contents, LuaVersion::Lua54));
    })
}

#[test]
#[cfg(feature = "luajit")]
fn test_luajit() {
    insta::glob!("inputs-luajit/*.lua", |path| {
        let contents = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(format(&contents, LuaVersion::LuaJIT));
    })
}

#[test]
#[cfg(feature = "cfxlua")]
fn test_cfxlua() {
    insta::glob!("inputs-cfxlua/*.lua", |path| {
        let contents = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(format(&contents, LuaVersion::CfxLua));
    })
}

#[test]
fn test_ignores() {
    insta::glob!("inputs-ignore/*.lua", |path| {
        let contents = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(format(&contents, LuaVersion::Lua51));
    })
}

#[test]
fn test_collapse_single_statement() {
    insta::glob!("inputs-collapse-single-statement/*.lua", |path| {
        let contents = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(format_code(
            &contents,
            Config {
                collapse_simple_statement: CollapseSimpleStatement::Always,
                ..Config::default()
            },
            None,
            OutputVerification::None
        )
        .unwrap());
    })
}

#[test]
fn test_collapse_simple_statement_input_preserves_singleline() {
    let config = Config {
        collapse_simple_statement: CollapseSimpleStatement::Input,
        ..Config::default()
    };

    insta::assert_snapshot!(
        format_code(
            r#"function foo() return  bar end
if x then return  y end
"#,
            config,
            None,
            OutputVerification::None
        )
        .unwrap(),
        @r###"
    function foo() return bar end
    if x then return y end
    "###
    );
}

#[test]
fn test_collapse_simple_statement_input_preserves_multiline() {
    let config = Config {
        collapse_simple_statement: CollapseSimpleStatement::Input,
        ..Config::default()
    };

    insta::assert_snapshot!(
        format_code(
            r#"function foo()
    return  bar
end
if x then
    return  y
end
"#,
            config,
            None,
            OutputVerification::None
        )
        .unwrap(),
        @r###"
    function foo()
    	return bar
    end
    if x then
    	return y
    end
    "###
    );
}

#[test]
fn test_collapse_simple_statement_input_preserves_empty_function_shape() {
    let config = Config {
        collapse_simple_statement: CollapseSimpleStatement::Input,
        ..Config::default()
    };

    insta::assert_snapshot!(
        format_code(
            r#"function singleline() end
function multiline()
end
"#,
            config,
            None,
            OutputVerification::None
        )
        .unwrap(),
        @r###"
    function singleline() end
    function multiline()
    end
    "###
    );
}

#[test]
fn test_collapse_simple_statement_input_respects_column_width() {
    let config = Config {
        collapse_simple_statement: CollapseSimpleStatement::Input,
        column_width: 40,
        ..Config::default()
    };

    insta::assert_snapshot!(
        format_code(
            r#"if foooooooooooooooooooooooooooooooooooooooo then return  bar end
local function foo(aaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbb, cccccccccccccccc) local x = 1 end
"#,
            config,
            None,
            OutputVerification::None
        )
        .unwrap(),
        @r###"
    if
    	foooooooooooooooooooooooooooooooooooooooo
    then
    	return bar
    end
    local function foo(
    	aaaaaaaaaaaaaaaaaaaa,
    	bbbbbbbbbbbbbbbbbbbb,
    	cccccccccccccccc
    )
    	local x = 1
    end
    "###
    );
}

#[test]
fn test_collapse_simple_statement_input_preserves_function_argument_hug() {
    let config = Config {
        collapse_simple_statement: CollapseSimpleStatement::Input,
        ..Config::default()
    };

    insta::assert_snapshot!(
        format_code(
            r#"task.spawn(function()

end)
x.SomeMethod("something", function()

end)
"#,
            config,
            None,
            OutputVerification::None
        )
        .unwrap(),
        @r###"
    task.spawn(function()
    end)
    x.SomeMethod("something", function()
    end)
    "###
    );
}

const COLLAPSE_FUNCTION_ARGUMENT_INPUT: &str = r#"pcall(function()
	return aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa == bbb
end, 5)
pcall(function() return aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa == bbb end, 5)
foo(1, function()
	return aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa == bbb
end)
pcall(function() return x end, 5)
"#;

#[test]
fn test_collapse_simple_statement_input_keeps_multiline_function_argument_hug() {
    let config = Config {
        collapse_simple_statement: CollapseSimpleStatement::Input,
        ..Config::default()
    };

    insta::assert_snapshot!(
        format_code(COLLAPSE_FUNCTION_ARGUMENT_INPUT, config, None, OutputVerification::None).unwrap(),
        @r###"
    pcall(function()
    	return aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa == bbb
    end, 5)
    pcall(
    	function() return aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa == bbb end,
    	5
    )
    foo(1, function()
    	return aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa == bbb
    end)
    pcall(function() return x end, 5)
    "###
    );
}

#[test]
fn test_collapse_simple_statement_always_function_argument_hug() {
    let config = Config {
        collapse_simple_statement: CollapseSimpleStatement::Always,
        ..Config::default()
    };

    insta::assert_snapshot!(
        format_code(COLLAPSE_FUNCTION_ARGUMENT_INPUT, config, None, OutputVerification::None).unwrap(),
        @r###"
    pcall(
    	function() return aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa == bbb end,
    	5
    )
    pcall(
    	function() return aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa == bbb end,
    	5
    )
    foo(
    	1,
    	function() return aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa == bbb end
    )
    pcall(function() return x end, 5)
    "###
    );
}

#[test]
fn test_assignment_var_list_spanning_multiple_lines() {
    // The variable list spans multiple lines (a multiline table constructor passed to a function
    // call), so only its last line (`}).g`) shares a line with the equals token. The width check
    // must measure that line, not the total length of the variable list: otherwise the function
    // parameters are incorrectly expanded onto multiple lines once the table grows.
    insta::assert_snapshot!(
        format_code(
            r#"f("s", {
	{ a = 1 },
	{ b = 2 },
	{ c = 3 },
}).g = function(h)
	return h
end
"#,
            Config {
                column_width: 40,
                ..Config::default()
            },
            None,
            OutputVerification::None
        )
        .unwrap(),
        @r###"
    f("s", {
    	{ a = 1 },
    	{ b = 2 },
    	{ c = 3 },
    }).g = function(h)
    	return h
    end
    "###
    );
}

#[test]
fn test_assignment_var_list_spanning_multiple_lines_still_expands_when_over_budget() {
    // Same shape as above, but the parameters genuinely do not fit after the last line of the
    // variable list, so they must still be expanded. This guards the fix from being too permissive.
    insta::assert_snapshot!(
        format_code(
            r#"f("s", {
	{ a = 1 },
}).g = function(first_argument, second_argument)
	return first_argument
end
"#,
            Config {
                column_width: 40,
                ..Config::default()
            },
            None,
            OutputVerification::None
        )
        .unwrap(),
        @r###"
    f("s", {
    	{ a = 1 },
    }).g = function(
    	first_argument,
    	second_argument
    )
    	return first_argument
    end
    "###
    );
}

#[test]
fn test_local_assignment_name_list_spanning_multiple_lines() {
    // The name list spans multiple lines because of the comment, so only its last line
    // (`variable_06, variable_07`) shares a line with the equals token. Measuring the total
    // length of the name list instead would expand the function parameters unnecessarily.
    insta::assert_snapshot!(
        format_code(
            r#"local variable_01, variable_02, variable_03, variable_04, variable_05, -- note
	variable_06, variable_07 = function(h)
	return h
end
"#,
            Config::default(),
            None,
            OutputVerification::None
        )
        .unwrap(),
        @r###"
    local variable_01,
    	variable_02,
    	variable_03,
    	variable_04,
    	variable_05, -- note
    	variable_06,
    	variable_07 = function(h)
    	return h
    end
    "###
    );
}

#[test]
#[cfg(feature = "luau")]
fn test_const_assignment_name_list_spanning_multiple_lines() {
    // Same as above, for Luau `const` declarations.
    insta::assert_snapshot!(
        format_code(
            r#"const a, -- note
	b = function(h)
	return h
end, 2
"#,
            Config {
                syntax: LuaVersion::Luau,
                column_width: 40,
                ..Config::default()
            },
            None,
            OutputVerification::None
        )
        .unwrap(),
        @r###"
    const a, -- note
    	b = function(h)
    	return h
    end, 2
    "###
    );
}

#[test]
#[cfg(feature = "luau")]
fn test_local_assignment_multiline_type_specifier() {
    // The type specifier spans multiple lines, so only its last line (`}`) shares a line with the
    // equals token. Its total length must not be counted, or the function parameters get expanded
    // unnecessarily.
    insta::assert_snapshot!(
        format_code(
            r#"local x: {
	a: string,
	b: string,
	c: string,
} = function(h)
	return h
end
"#,
            Config {
                syntax: LuaVersion::Luau,
                column_width: 40,
                ..Config::default()
            },
            None,
            OutputVerification::None
        )
        .unwrap(),
        @r###"
    local x: {
    	a: string,
    	b: string,
    	c: string,
    } = function(h)
    	return h
    end
    "###
    );
}

#[test]
#[cfg(feature = "luau")]
fn test_const_assignment_multiline_type_specifier() {
    // Same as above, for Luau `const` declarations.
    insta::assert_snapshot!(
        format_code(
            r#"const x: {
	a: string,
	b: string,
	c: string,
} = function(h)
	return h
end
"#,
            Config {
                syntax: LuaVersion::Luau,
                column_width: 40,
                ..Config::default()
            },
            None,
            OutputVerification::None
        )
        .unwrap(),
        @r###"
    const x: {
    	a: string,
    	b: string,
    	c: string,
    } = function(h)
    	return h
    end
    "###
    );
}

#[test]
fn test_preserve_block_newline_gaps() {
    insta::glob!("inputs-preserve-block-newline-gaps/*.lua", |path| {
        let contents = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(format_code(
            &contents,
            Config {
                block_newline_gaps: BlockNewlineGaps::Preserve,
                ..Config::default()
            },
            None,
            OutputVerification::None
        )
        .unwrap());
    })
}

// Collapse simple statement for goto
#[test]
#[cfg(feature = "lua52")]
fn test_collapse_single_statement_lua_52() {
    insta::assert_snapshot!(
        format_code(
            r###"
            if key == "s" then
                goto continue
            end
            "###,
            Config {
                syntax: LuaVersion::Lua52,
                collapse_simple_statement: CollapseSimpleStatement::Always,
                ..Config::default()
            },
            None,
            OutputVerification::None
        )
        .unwrap(),
        @r###"
    if key == "s" then goto continue end
    "###
    );
}

#[test]
fn test_sort_requires() {
    insta::glob!("inputs-sort-requires/*.lua", |path| {
        let contents = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(format_code(
            &contents,
            Config {
                sort_requires: SortRequiresConfig { enabled: true },
                ..Config::default()
            },
            None,
            OutputVerification::None
        )
        .unwrap());
    })
}

#[test]
#[cfg(feature = "luau")]
fn test_sort_requires_luau_const() {
    let input = r#"const Zebra = require("Zebra") :: any
local Apple = require("Apple")
const Banana: any = require("Banana")
const Players = game:GetService("Players")
const Lighting = game:GetService("Lighting")
local Workspace = game:GetService("Workspace")

const SplitZ = require("SplitZ")
local value = 1
const SplitA = require("SplitA")
"#;

    let output = format_code(
        input,
        Config {
            syntax: LuaVersion::Luau,
            sort_requires: SortRequiresConfig { enabled: true },
            ..Config::default()
        },
        None,
        OutputVerification::None,
    )
    .unwrap();

    assert_eq!(
        output,
        r#"local Apple = require("Apple")
const Banana: any = require("Banana")
const Zebra = require("Zebra") :: any
const Lighting = game:GetService("Lighting")
const Players = game:GetService("Players")
local Workspace = game:GetService("Workspace")

const SplitZ = require("SplitZ")
local value = 1
const SplitA = require("SplitA")
"#
    );
}

#[test]
#[cfg(feature = "luau")]
fn test_sort_requires_luau_rebound_require() {
    let input = r#"local Beta = require("Beta")
local utils = require("utils")
local Alpha = require("Alpha")
const require = require(script.Loader) :: any
local Zebra = require("Zebra")
const Apple = require("Apple")
"#;

    let output = format_code(
        input,
        Config {
            syntax: LuaVersion::Luau,
            sort_requires: SortRequiresConfig { enabled: true },
            ..Config::default()
        },
        None,
        OutputVerification::None,
    )
    .unwrap();

    assert_eq!(
        output,
        r#"local Alpha = require("Alpha")
local Beta = require("Beta")
local utils = require("utils")
const require = require(script.Loader) :: any
const Apple = require("Apple")
local Zebra = require("Zebra")
"#
    );
}

#[test]
fn test_crlf_in_multiline_comments() {
    // We need to do this outside of insta since it normalises line endings to LF
    let code = r#"
local a = "testing"
--[[
    This comment
    is multiline
    and we want to ensure the line endings
    convert to CRLF
]]
local x = 1
"#;

    let code_crlf = code.lines().collect::<Vec<_>>().join("\r\n");
    let output = format(&code_crlf, LuaVersion::Lua51);
    assert_eq!(output.find("\r\n"), None);
}

#[test]
fn test_crlf_in_multiline_strings() {
    // We need to do this outside of insta since it normalises line endings to LF
    let code = r###"
local a = [[
    This string
    is multiline
    and we want to ensure the line endings
    convert to CRLF
]]
local x = 1
"###;

    let code_crlf = code.lines().collect::<Vec<_>>().join("\r\n");
    let output = format(&code_crlf, LuaVersion::Lua51);
    assert_eq!(output.find("\r\n"), None);
}

/// Comments are lifted out of trivia and re-emitted without being reformatted, so each way of
/// doing that is exercised: the source's `\r` must not survive into the output, otherwise the
/// configured line ending gets appended after it (`\r\r\n`) and formatting is not idempotent.
fn assert_crlf_normalised(input: &str) {
    let input = input.replace('\n', "\r\n");

    for line_endings in [LineEndings::Windows, LineEndings::Unix] {
        let config = Config {
            line_endings,
            ..Config::default()
        };
        let once = format_code(&input, config, None, OutputVerification::None).unwrap();
        let expected_eol = match line_endings {
            LineEndings::Windows => "\r\n",
            LineEndings::Unix => "\n",
        };
        assert_eq!(
            once.replace("\r\n", "\n").replace('\n', expected_eol),
            once,
            "unexpected line endings with {:?}: {:?}",
            line_endings,
            once
        );

        let twice = format_code(&once, config, None, OutputVerification::None).unwrap();
        assert_eq!(
            once, twice,
            "formatting is not idempotent for CRLF input with {:?}",
            line_endings
        );
    }
}

#[test]
fn test_crlf_comment_in_binop_chain() {
    assert_crlf_normalised(
        "local x = \"a\"\n\t.. \"b\"\n\t-- comment\n\t.. \"c\"\nreturn x -- trailing\n",
    );
}

#[test]
fn test_crlf_comments_around_semicolon() {
    assert_crlf_normalised("local x = 1 -- a\n; -- b\nlocal y = 2\n");
}

#[test]
fn test_crlf_comments_around_assignment_equals() {
    assert_crlf_normalised("local x -- a\n= -- b\n\t1\nx -- c\n= -- d\n\t2\n");
}

#[test]
fn test_crlf_comments_around_table_field_equals() {
    assert_crlf_normalised("local t = {\n\ta -- a\n\t= -- b\n\t1,\n\t-- c\n\tb = 2, -- d\n}\n");
}

#[test]
fn test_crlf_comments_around_parentheses() {
    assert_crlf_normalised("local x = ( -- a\n\ty -- b\n) -- c\n");
}

#[test]
fn test_crlf_comments_around_function_arguments() {
    assert_crlf_normalised("call(a, -- a\n\tb, -- b\n\tc -- c\n)\n");
}

#[test]
fn test_crlf_comments_in_block_statements() {
    assert_crlf_normalised(
        "if a then -- a\n\t-- b\nelseif b then -- c\nelse -- d\nend -- e\nfor i = 1, 2 do -- f\nend\n",
    );
}

#[cfg(feature = "luau")]
#[test]
fn test_crlf_comments_in_luau_types() {
    assert_crlf_normalised("type Foo<T> = -- a\n\tT\ntype Bar = A -- b\n\t-- c\n\t| B\n");
}
