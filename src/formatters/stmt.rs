#[cfg(feature = "luau")]
use crate::formatters::assignment::format_const_assignment;
#[cfg(any(feature = "luau", feature = "cfxlua"))]
use crate::formatters::compound_assignment::format_compound_assignment;
#[cfg(feature = "luau")]
use crate::formatters::functions::format_const_function;
#[cfg(any(feature = "lua52", feature = "luajit"))]
use crate::formatters::goto::{format_goto, format_goto_no_trivia, format_label};
#[cfg(feature = "luau")]
use crate::formatters::luau::{
    format_exported_type_declaration, format_exported_type_function, format_if_condition_binding,
    format_type_declaration_stmt, format_type_function_stmt, format_type_specifier,
    if_condition_binding_width,
};
use crate::{
    context::{create_indent_trivia, create_newline_trivia, Context, FormatNode},
    fmt_symbol,
    formatters::{
        assignment::{
            format_assignment, format_assignment_no_trivia, format_local_assignment,
            format_local_assignment_no_trivia,
        },
        block::{format_block, format_last_stmt_no_trivia},
        expression::{format_expression, hang_expression_trailing_newline},
        functions::{format_function_call, format_function_declaration, format_local_function},
        general::{
            format_end_token, format_punctuated, format_punctuated_multiline,
            format_token_reference, EndTokenType,
        },
        trivia::{
            strip_trivia, FormatTriviaType, UpdateLeadingTrivia, UpdateTrailingTrivia, UpdateTrivia,
        },
        trivia_util::{
            self, CommentSearch, GetLeadingTrivia, GetTrailingTrivia, HasInlineComments,
        },
    },
    shape::Shape,
};
#[cfg(feature = "luau")]
use full_moon::ast::luau::ConditionBinding;
use full_moon::{
    ast::{
        punctuated::Punctuated, Block, Call, Do, ElseIf, Expression, FunctionArgs, FunctionCall,
        GenericFor, If, NumericFor, Repeat, Stmt, Suffix, While,
    },
    tokenizer::{Token, TokenKind, TokenReference, TokenType},
};

macro_rules! fmt_stmt {
    ($ctx:expr, $value:ident, $shape:ident, { $($(#[$inner:meta])* $operator:ident = $output:ident,)+ }) => {
        match $value {
            $(
                $(#[$inner])*
                Stmt::$operator(stmt) => Stmt::$operator($output($ctx, stmt, $shape).into()),
            )+
            other => panic!("unknown node {:?}", other),
        }
    };
}

/// Removes parentheses around a condition, if present.
/// Called only for condition expression (if ... then, while ... do, etc.)
pub fn remove_condition_parentheses(expression: Expression) -> Expression {
    match expression.to_owned() {
        Expression::Parentheses {
            expression: inner_expression,
            ..
        } => {
            let (_, comments) = trivia_util::take_trailing_comments(&expression);
            inner_expression.update_trailing_trivia(FormatTriviaType::Append(comments))
        }
        _ => expression,
    }
}

/// Format a Do node
pub fn format_do_block(ctx: &Context, do_block: &Do, shape: Shape) -> Do {
    // Create trivia
    let leading_trivia = FormatTriviaType::Append(vec![create_indent_trivia(ctx, shape)]);
    let trailing_trivia = FormatTriviaType::Append(vec![create_newline_trivia(ctx)]);

    let do_token = fmt_symbol!(ctx, do_block.do_token(), "do", shape)
        .update_trivia(leading_trivia.to_owned(), trailing_trivia.to_owned());
    let block_shape = shape.reset().increment_block_indent();
    let block = format_block(ctx, do_block.block(), block_shape);
    let end_token = format_end_token(
        ctx,
        do_block.end_token(),
        EndTokenType::IndentComments,
        shape,
    )
    .update_trivia(leading_trivia, trailing_trivia);

    do_block
        .to_owned()
        .with_do_token(do_token)
        .with_block(block)
        .with_end_token(end_token)
}

/// Determine if we should hug the generic for.
/// This should only happen when there is a single expression, which is a function call containing
/// a single table, and there are no comments which will affect it
fn hug_generic_for(expressions: &Punctuated<Expression>) -> bool {
    if expressions.len() != 1 {
        return false;
    }

    let expression = expressions.iter().next().unwrap();

    // Ensure no comments
    if expression.has_leading_comments(CommentSearch::All)
        || expression.has_trailing_comments(CommentSearch::All)
    {
        return false;
    }

    match expression {
        // Ensure is function call
        Expression::FunctionCall(function_call) => {
            let mut suffixes = function_call.suffixes();
            // Test next 2 available suffixes
            match (suffixes.next(), suffixes.next()) {
                // Ensure at least one suffix, and only one suffix
                (Some(Suffix::Call(Call::AnonymousCall(function_args))), None) => {
                    match function_args.as_ref() {
                        // Ensure suffix is a call with a single table constructor as argument
                        FunctionArgs::TableConstructor(_) => true,
                        FunctionArgs::Parentheses { arguments, .. } => {
                            let mut arguments = arguments.iter();
                            // Test next 2 available arguments
                            match (arguments.next(), arguments.next()) {
                                // Ensure at least one argument, and only one argument
                                // And that the argument is a table constructor
                                (Some(Expression::TableConstructor(_)), None) => true,
                                _ => false,
                            }
                        }
                        _ => false,
                    }
                }
                _ => false,
            }
        }
        _ => false,
    }
}

/// Format a GenericFor node
pub fn format_generic_for(ctx: &Context, generic_for: &GenericFor, shape: Shape) -> GenericFor {
    // Create trivia
    let leading_trivia = vec![create_indent_trivia(ctx, shape)];
    let trailing_trivia = vec![create_newline_trivia(ctx)];

    let for_token = fmt_symbol!(ctx, generic_for.for_token(), "for ", shape)
        .update_leading_trivia(FormatTriviaType::Append(leading_trivia.to_owned()));
    let shape = shape + 4; // 4 = "for "

    // Format the names on a single line
    // If it goes over the column width, or contains comments, then format it multiline
    let singleline_names =
        format_punctuated(ctx, generic_for.names(), shape, format_token_reference);
    let singleline_shape = shape.take_first_line(&singleline_names);

    // Format the type specifiers, if present, and add them to the shape
    #[cfg(feature = "luau")]
    let type_specifiers: Vec<_> = generic_for
        .type_specifiers()
        .map(|x| x.map(|type_specifier| format_type_specifier(ctx, type_specifier, shape)))
        .collect();

    #[cfg(feature = "luau")]
    let singleline_shape = singleline_shape
        + type_specifiers.iter().fold(0, |acc, x| {
            acc + x
                .as_ref()
                .map_or(0, |type_specifier| type_specifier.to_string().len())
        });

    let require_names_multiline = trivia_util::contains_comments(generic_for.names())
        || trivia_util::spans_multiple_lines(&singleline_names)
        || singleline_shape.over_budget();

    let for_token = match require_names_multiline {
        true => fmt_symbol!(ctx, generic_for.for_token(), "for", shape)
            .update_leading_trivia(FormatTriviaType::Append(leading_trivia.to_owned())),
        false => for_token,
    };

    let names = match require_names_multiline {
        true => {
            let shape = shape.reset().increment_additional_indent();
            format_punctuated_multiline(
                ctx,
                generic_for.names(),
                shape,
                format_token_reference,
                None,
            )
            .update_leading_trivia(FormatTriviaType::Append(vec![
                create_newline_trivia(ctx),
                create_indent_trivia(ctx, shape),
            ]))
        }
        false => singleline_names,
    };

    let shape = match require_names_multiline {
        true => shape.reset() + 3,     // 3 = "in "
        false => singleline_shape + 4, // 4 = " in "
    };

    // Format the expression list on a single line, and see if it needs expanding
    let singleline_expr =
        format_punctuated(ctx, generic_for.expressions(), shape, format_expression);
    let singleline_expr_shape = shape.take_first_line(&singleline_expr);
    let requires_expr_multiline = (generic_for
        .in_token()
        .has_trailing_comments(CommentSearch::All)
        || trivia_util::contains_comments(generic_for.expressions())
        || trivia_util::spans_multiple_lines(&singleline_expr)
        || singleline_expr_shape.over_budget())
        && !hug_generic_for(generic_for.expressions());

    let in_token = match (require_names_multiline, requires_expr_multiline) {
        (true, true) => fmt_symbol!(ctx, generic_for.in_token(), "in", shape)
            .update_leading_trivia(FormatTriviaType::Append(vec![
                create_newline_trivia(ctx),
                create_indent_trivia(ctx, shape),
            ])),
        (true, false) => fmt_symbol!(ctx, generic_for.in_token(), "in ", shape)
            .update_leading_trivia(FormatTriviaType::Append(vec![
                create_newline_trivia(ctx),
                create_indent_trivia(ctx, shape),
            ])),
        (false, true) => fmt_symbol!(ctx, generic_for.in_token(), " in", shape),
        (false, false) => fmt_symbol!(ctx, generic_for.in_token(), " in ", shape),
    };

    // Expand the expression list if necessary
    let expr_list = match requires_expr_multiline {
        true => {
            let shape = shape.reset().increment_additional_indent();
            let expr_list = format_punctuated_multiline(
                ctx,
                generic_for.expressions(),
                shape,
                format_expression,
                None,
            );
            trivia_util::prepend_newline_indent(ctx, &expr_list, shape)
        }
        false => singleline_expr,
    };

    let do_token = match requires_expr_multiline {
        true => fmt_symbol!(ctx, generic_for.do_token(), "do", shape).update_leading_trivia(
            FormatTriviaType::Append(vec![
                create_newline_trivia(ctx),
                create_indent_trivia(ctx, shape),
            ]),
        ),
        false => fmt_symbol!(ctx, generic_for.do_token(), " do", shape),
    }
    .update_trailing_trivia(FormatTriviaType::Append(trailing_trivia));

    let block_shape = shape.reset().increment_block_indent();
    let block = format_block(ctx, generic_for.block(), block_shape);

    let end_token = format_end_token(
        ctx,
        generic_for.end_token(),
        EndTokenType::IndentComments,
        shape,
    )
    .update_trivia(
        FormatTriviaType::Append(leading_trivia),
        FormatTriviaType::Append(vec![create_newline_trivia(ctx)]), // trailing_trivia was emptied when it was appended to names_comment_buf
    );

    let generic_for = generic_for.to_owned();
    #[cfg(feature = "luau")]
    let generic_for = generic_for.with_type_specifiers(type_specifiers);
    generic_for
        .with_for_token(for_token)
        .with_names(names)
        .with_in_token(in_token)
        .with_expressions(expr_list)
        .with_do_token(do_token)
        .with_block(block)
        .with_end_token(end_token)
}

/// Given some trivia (particularly comments), this function computes whether we should
/// indent leading comments on a elseif/else token, one level further. i.e.:
/// ```lua
/// -- comment
/// elseif
///     -- comment
/// else
/// ```
/// If the comment was originally indented at a level higher than the current level,
/// then we will indent it one level further.
fn should_indent_further<'a>(trivia: impl Iterator<Item = &'a Token>, shape: Shape) -> bool {
    let current_indent_level = shape.indent().block_indent() + shape.indent().additional_indent();
    let mut iter = trivia.peekable();

    while let Some(trivia) = iter.next() {
        let next_trivia = iter.peek();

        if let Some(next_trivia) = next_trivia {
            if let TokenType::Whitespace { characters } = trivia.token_type() {
                if matches!(
                    next_trivia.token_kind(),
                    TokenKind::SingleLineComment | TokenKind::MultiLineComment
                ) {
                    // Only use the "last line" of the whitespace, i.e. after all newlines
                    let last_line = characters
                        .chars()
                        .rev()
                        .take_while(|c| !matches!(c, '\n' | '\r'));

                    let indent_level = if last_line.clone().any(|c| matches!(c, '\t')) {
                        last_line.filter(|c| matches!(c, '\t')).count()
                    } else {
                        last_line.filter(|c| matches!(c, ' ')).count()
                            / shape.indent().configured_indent_width()
                    };

                    if indent_level > current_indent_level {
                        return true;
                    }
                }
            }
        }
    }

    false
}

/// Prepares a multilined `if local` / `if const` binding: puts a newline after `=` when the condition
/// hangs below it, and moves the binding onto its own line when the keyword has trailing comments.
#[cfg(feature = "luau")]
fn hang_if_condition_binding(
    ctx: &Context,
    binding: ConditionBinding,
    shape: Shape,
    hang_condition: bool,
    keyword_has_comments: bool,
) -> ConditionBinding {
    let newline = vec![create_newline_trivia(ctx)];
    let equal_token = if !hang_condition {
        binding.equal_token().to_owned()
    } else if binding
        .equal_token()
        .has_trailing_comments(CommentSearch::All)
    {
        binding
            .equal_token()
            .update_trailing_trivia(FormatTriviaType::Append(newline))
    } else {
        binding
            .equal_token()
            .update_trailing_trivia(FormatTriviaType::Replace(newline))
    };
    let binding = binding.with_equal_token(equal_token);

    if keyword_has_comments {
        let indent = create_indent_trivia(ctx, shape.reset().increment_additional_indent());
        let local_token = binding
            .local_token()
            .update_leading_trivia(FormatTriviaType::Append(vec![indent]));
        binding.with_local_token(local_token)
    } else {
        binding
    }
}

/// Formats an ElseIf node - This must always reside within format_if
fn format_else_if(ctx: &Context, else_if_node: &ElseIf, shape: Shape) -> ElseIf {
    // Calculate trivia
    let shape = shape.reset();
    let leading_trivia = vec![create_indent_trivia(ctx, shape)];
    let trailing_trivia = vec![create_newline_trivia(ctx)];

    // Remove parentheses around the condition
    let condition = remove_condition_parentheses(else_if_node.condition().to_owned());

    // Format the `local <name> =` binding (`if local` / `if const`), if present
    #[cfg(feature = "luau")]
    let binding_has_comments = else_if_node
        .binding()
        .is_some_and(trivia_util::contains_comments);
    #[cfg(not(feature = "luau"))]
    let binding_has_comments = false;
    #[cfg(feature = "luau")]
    let binding = else_if_node
        .binding()
        .map(|binding| format_if_condition_binding(ctx, binding, shape));
    #[cfg(feature = "luau")]
    let binding_width = binding.as_ref().map_or(0, if_condition_binding_width);
    #[cfg(not(feature = "luau"))]
    let binding_width = 0;

    // Compute the indent
    let end_token_type =
        if should_indent_further(else_if_node.else_if_token().leading_trivia(), shape) {
            EndTokenType::IndentComments
        } else {
            EndTokenType::InlineComments
        };

    let elseif_token = format_end_token(ctx, else_if_node.else_if_token(), end_token_type, shape);
    let singleline_condition = format_expression(ctx, &condition, shape + 7 + binding_width);
    let singleline_then_token = fmt_symbol!(ctx, else_if_node.then_token(), " then", shape);

    // Determine if we need to hang the condition
    let singleline_shape =
        shape + (7 + 5 + binding_width + strip_trivia(&singleline_condition).to_string().len()); // 7 = "elseif ", 5 = " then"
    let require_multiline_expression = singleline_shape.over_budget()
        || else_if_node
            .else_if_token()
            .has_trailing_comments(CommentSearch::All)
        || else_if_node
            .then_token()
            .has_leading_comments(CommentSearch::All)
        || binding_has_comments
        || trivia_util::contains_comments(&condition);

    // When multilining with a binding, the binding stays on the `elseif` line and the condition
    // hangs below it, so the newline goes after the binding rather than after `elseif`.
    #[cfg(feature = "luau")]
    let elseif_token_has_comments = else_if_node
        .else_if_token()
        .has_trailing_comments(CommentSearch::All);
    #[cfg(not(feature = "luau"))]
    let elseif_token_has_comments = false;

    #[cfg(feature = "luau")]
    let hang_condition = require_multiline_expression
        && (binding.is_none()
            || singleline_shape.over_budget()
            || binding_has_comments
            || trivia_util::contains_comments(&condition));
    #[cfg(not(feature = "luau"))]
    let hang_condition = require_multiline_expression;

    #[cfg(feature = "luau")]
    let binding = binding.map(|binding| {
        hang_if_condition_binding(
            ctx,
            binding,
            shape,
            hang_condition,
            elseif_token_has_comments,
        )
    });

    #[cfg(feature = "luau")]
    let has_binding = binding.is_some();
    #[cfg(not(feature = "luau"))]
    let has_binding = false;

    let elseif_token =
        if require_multiline_expression && (!has_binding || elseif_token_has_comments) {
            elseif_token
                .update_trailing_trivia(FormatTriviaType::Append(vec![create_newline_trivia(ctx)]))
        } else {
            elseif_token.update_trailing_trivia(FormatTriviaType::Append(vec![Token::new(
                TokenType::spaces(1),
            )]))
        }
        .update_leading_trivia(FormatTriviaType::Append(leading_trivia.to_owned()));

    let condition = match hang_condition {
        true => {
            let shape = shape.reset().increment_additional_indent();
            hang_expression_trailing_newline(ctx, &condition, shape, None).update_leading_trivia(
                FormatTriviaType::Append(vec![create_indent_trivia(ctx, shape)]),
            )
        }
        false if require_multiline_expression => singleline_condition
            .update_trailing_trivia(FormatTriviaType::Append(vec![create_newline_trivia(ctx)])),
        false => singleline_condition,
    };

    let then_token = match require_multiline_expression {
        true => format_end_token(
            ctx,
            else_if_node.then_token(),
            EndTokenType::IndentComments,
            shape,
        )
        .update_leading_trivia(FormatTriviaType::Append(leading_trivia)),
        false => singleline_then_token,
    }
    .update_trailing_trivia(FormatTriviaType::Append(trailing_trivia));

    let block_shape = shape.reset().increment_block_indent();
    let block = format_block(ctx, else_if_node.block(), block_shape);

    let else_if_node = else_if_node
        .to_owned()
        .with_else_if_token(elseif_token)
        .with_condition(condition)
        .with_then_token(then_token)
        .with_block(block);

    #[cfg(feature = "luau")]
    let else_if_node = else_if_node.with_binding(binding);

    else_if_node
}

/// Checks to see whether an [`If`] statement matches the structure of an "if guard".
/// ```lua
/// if condition then return expr end
/// ```
/// If we have an if guard, we can keep the statement single line - provided that a few key observations hold:
/// - There is no elseif/else block
/// - The body of the if block only contains a single [`LastStmt`] (note, this LastStmt may have multiple expressions e.g. `return foo, bar`)
/// - There are no internal comments within the block
///
/// We will also check if the statement surpasses the column width, or if the condition required multilining (handled outside of this function)
fn is_if_guard(if_node: &If) -> bool {
    if_node.else_if().is_none()
        && if_node.else_block().is_none()
        && trivia_util::is_block_simple(if_node.block())
        && !trivia_util::contains_comments(if_node.block())
        && !trivia_util::contains_comments(if_node.then_token())
}

/// Format an If node
pub fn format_if(ctx: &Context, if_node: &If, shape: Shape) -> If {
    const IF_LEN: usize = "if ".len();
    const THEN_LEN: usize = " then".len();

    // Calculate trivia
    let leading_trivia = vec![create_indent_trivia(ctx, shape)];
    let trailing_trivia = vec![create_newline_trivia(ctx)];

    // Remove parentheses around the condition
    let condition = remove_condition_parentheses(if_node.condition().to_owned());

    // Format the `local <name> =` binding (`if local` / `if const`), if present
    #[cfg(feature = "luau")]
    let binding_has_comments = if_node
        .binding()
        .is_some_and(trivia_util::contains_comments);
    #[cfg(not(feature = "luau"))]
    let binding_has_comments = false;
    #[cfg(feature = "luau")]
    let binding = if_node
        .binding()
        .map(|binding| format_if_condition_binding(ctx, binding, shape));
    #[cfg(feature = "luau")]
    let binding_width = binding.as_ref().map_or(0, if_condition_binding_width);
    #[cfg(not(feature = "luau"))]
    let binding_width = 0;

    let singleline_if_token = fmt_symbol!(ctx, if_node.if_token(), "if ", shape);
    let singleline_condition =
        format_expression(ctx, &condition, shape + IF_LEN + THEN_LEN + binding_width);
    let singleline_then_token = fmt_symbol!(ctx, if_node.then_token(), " then", shape);

    // Determine if we need to hang the condition
    let singleline_shape = shape
        + (IF_LEN
            + THEN_LEN
            + binding_width
            + strip_trivia(&singleline_condition).to_string().len());
    let require_multiline_expression = singleline_shape.over_budget()
        || if_node.if_token().has_trailing_comments(CommentSearch::All)
        || if_node
            .then_token()
            .has_leading_comments(CommentSearch::All)
        || binding_has_comments
        || trivia_util::contains_comments(&condition);

    if !require_multiline_expression
        && is_if_guard(if_node)
        && ctx.should_collapse_simple_conditional(if_node)
    {
        // Rather than deferring to `format_block()`, since we know that there is only a single Stmt or LastStmt in the block, we can format it immediately
        // We need to modify the formatted LastStmt, since it will have automatically added leading/trailing trivia we don't want
        // We assume that there is only a laststmt present in the block - the callee of this function should have already checked for this
        // INVARIANT: this stmt has no leading/trailing comments, as this is checked in `is_if_guard`
        // This means we can replace trivia completely
        debug_assert!(!trivia_util::contains_comments(if_node.block()));
        let stmt_leading_trivia = FormatTriviaType::Replace(vec![Token::new(TokenType::spaces(1))]);
        let stmt_trailing_trivia =
            FormatTriviaType::Replace(vec![Token::new(TokenType::spaces(1))]);

        let block = if let Some(stmt) = if_node.block().stmts().next() {
            let stmt = format_stmt_no_trivia(ctx, stmt, singleline_shape)
                .update_trivia(stmt_leading_trivia, stmt_trailing_trivia);

            Block::new().with_stmts(vec![(stmt, None)])
        } else if let Some(last_stmt) = if_node.block().last_stmt() {
            let last_stmt = format_last_stmt_no_trivia(ctx, last_stmt, singleline_shape)
                .update_trivia(stmt_leading_trivia, stmt_trailing_trivia);

            Block::new().with_last_stmt(Some((last_stmt, None)))
        } else {
            panic!("'if guard' conditional but has no body");
        };

        let end_token = format_end_token(
            ctx,
            if_node.end_token(),
            EndTokenType::IndentComments,
            shape,
        )
        .update_trailing_trivia(FormatTriviaType::Append(trailing_trivia.clone()));

        let singleline_if = if_node
            .to_owned()
            .with_if_token(
                singleline_if_token
                    .update_leading_trivia(FormatTriviaType::Append(leading_trivia.clone())),
            )
            .with_condition(singleline_condition.clone())
            .with_then_token(singleline_then_token.clone())
            .with_block(block)
            .with_end_token(end_token);

        #[cfg(feature = "luau")]
        let singleline_if = singleline_if.with_binding(binding.clone());

        // See if it fits under the column width. If it does, bail early and return this singleline if
        if !shape
            .add_width(strip_trivia(&singleline_if).to_string().len())
            .over_budget()
        {
            return singleline_if;
        }
    }

    // When multilining with a binding, the binding stays on the `if` line and the condition hangs
    // below it, so the newline goes after the binding rather than after `if`.
    #[cfg(feature = "luau")]
    let if_token_has_comments = if_node.if_token().has_trailing_comments(CommentSearch::All);
    #[cfg(not(feature = "luau"))]
    let if_token_has_comments = false;

    #[cfg(feature = "luau")]
    let hang_condition = require_multiline_expression
        && (binding.is_none()
            || singleline_shape.over_budget()
            || binding_has_comments
            || trivia_util::contains_comments(&condition));
    #[cfg(not(feature = "luau"))]
    let hang_condition = require_multiline_expression;

    #[cfg(feature = "luau")]
    let binding = binding.map(|binding| {
        hang_if_condition_binding(ctx, binding, shape, hang_condition, if_token_has_comments)
    });

    #[cfg(feature = "luau")]
    let has_binding = binding.is_some();
    #[cfg(not(feature = "luau"))]
    let has_binding = false;

    let if_token = if require_multiline_expression && (!has_binding || if_token_has_comments) {
        fmt_symbol!(ctx, if_node.if_token(), "if", shape)
            .update_trailing_trivia(FormatTriviaType::Append(vec![create_newline_trivia(ctx)]))
    } else {
        singleline_if_token
    }
    .update_leading_trivia(FormatTriviaType::Append(leading_trivia.to_owned()));

    let condition = match hang_condition {
        true => {
            let shape = shape.reset().increment_additional_indent();
            hang_expression_trailing_newline(ctx, &condition, shape, None).update_leading_trivia(
                FormatTriviaType::Append(vec![create_indent_trivia(ctx, shape)]),
            )
        }
        false if require_multiline_expression => singleline_condition
            .update_trailing_trivia(FormatTriviaType::Append(vec![create_newline_trivia(ctx)])),
        false => singleline_condition,
    };

    let then_token = match require_multiline_expression {
        true => format_end_token(
            ctx,
            if_node.then_token(),
            EndTokenType::IndentComments,
            shape,
        )
        .update_leading_trivia(FormatTriviaType::Append(leading_trivia.to_owned())),
        false => singleline_then_token,
    }
    .update_trailing_trivia(FormatTriviaType::Append(trailing_trivia.to_owned()));

    let block_shape = shape.reset().increment_block_indent();
    let block = format_block(ctx, if_node.block(), block_shape);

    let end_token = format_end_token(
        ctx,
        if_node.end_token(),
        EndTokenType::IndentComments,
        shape,
    )
    .update_trivia(
        FormatTriviaType::Append(leading_trivia.to_owned()),
        FormatTriviaType::Append(trailing_trivia.to_owned()),
    );

    let else_if = if_node.else_if().map(|else_if| {
        else_if
            .iter()
            .map(|else_if| format_else_if(ctx, else_if, shape))
            .collect()
    });

    let (else_token, else_block) = match (if_node.else_token(), if_node.else_block()) {
        (Some(else_token), Some(else_block)) => {
            // Compute the indent level on else token
            let end_token_type = if should_indent_further(else_token.leading_trivia(), shape) {
                EndTokenType::IndentComments
            } else {
                EndTokenType::InlineComments
            };

            let else_token = format_end_token(ctx, else_token, end_token_type, shape)
                .update_trivia(
                    FormatTriviaType::Append(leading_trivia),
                    FormatTriviaType::Append(trailing_trivia),
                );
            let else_block_shape = shape.reset().increment_block_indent();
            let else_block = format_block(ctx, else_block, else_block_shape);

            (Some(else_token), Some(else_block))
        }
        (None, None) => (None, None),
        _ => unreachable!("Got an else token with no else block or vice versa"),
    };

    let if_node = if_node
        .to_owned()
        .with_if_token(if_token)
        .with_condition(condition)
        .with_then_token(then_token)
        .with_block(block)
        .with_else_if(else_if)
        .with_else_token(else_token)
        .with_else(else_block)
        .with_end_token(end_token);

    #[cfg(feature = "luau")]
    let if_node = if_node.with_binding(binding);

    if_node
}

/// Puts each leading comment of an expression on its own line, and indents the expression below them.
/// This expects the preceding token to end with a newline.
fn indent_expression_with_leading_comments(
    ctx: &Context,
    expression: &Expression,
    shape: Shape,
) -> Expression {
    let leading_trivia = expression
        .leading_comments()
        .into_iter()
        .flat_map(|comment| {
            [
                create_indent_trivia(ctx, shape),
                comment,
                create_newline_trivia(ctx),
            ]
        })
        .chain(std::iter::once(create_indent_trivia(ctx, shape)))
        .collect();

    expression.update_leading_trivia(FormatTriviaType::Replace(leading_trivia))
}

/// Formats a separator (`=` or `,`) in the header of a numeric for loop, and the expression after it.
/// `comments` are the comments found between the previous part of the header and the expression.
/// If there is a single-line comment in between, then the expression must go onto its own line, otherwise it would
/// be commented out. In this case, all of `comments` are placed after the separator.
fn hang_numeric_for_expression(
    ctx: &Context,
    separator: TokenReference,
    comments: Vec<Token>,
    expression: &Expression,
    shape: Shape,
) -> (TokenReference, Expression) {
    let shape = shape.reset().increment_additional_indent();

    let mut trailing_trivia = Vec::new();
    let mut on_new_line = false;
    for comment in comments {
        trailing_trivia.push(match on_new_line {
            true => create_indent_trivia(ctx, shape),
            false => Token::new(TokenType::spaces(1)),
        });
        on_new_line = trivia_util::trivia_is_singleline_comment(&comment);
        trailing_trivia.push(comment);
        if on_new_line {
            trailing_trivia.push(create_newline_trivia(ctx));
        }
    }
    if !on_new_line {
        trailing_trivia.push(create_newline_trivia(ctx));
    }

    let separator = separator.update_trivia(
        FormatTriviaType::Replace(vec![]),
        FormatTriviaType::Replace(trailing_trivia),
    );
    let expression = indent_expression_with_leading_comments(
        ctx,
        &format_expression(ctx, expression, shape),
        shape,
    );

    (separator, expression)
}

/// Formats a comma in the header of a numeric for loop, and the expressions on both sides of it.
/// `previous` should already be formatted.
fn format_numeric_for_comma(
    ctx: &Context,
    previous: Expression,
    comma: &TokenReference,
    next: &Expression,
    shape: Shape,
) -> (Expression, TokenReference, Expression) {
    let comments: Vec<Token> = trivia_util::comments(comma.leading_trivia())
        .chain(trivia_util::comments(comma.trailing_trivia()))
        .collect();

    if previous.has_trailing_comments(CommentSearch::Single)
        || comments
            .iter()
            .any(trivia_util::trivia_is_singleline_comment)
        || next.has_leading_comments(CommentSearch::Single)
    {
        let comments = trivia_util::comments(previous.trailing_trivia().iter())
            .chain(comments)
            .collect();
        let previous = previous.update_trailing_trivia(FormatTriviaType::Replace(vec![]));
        let (comma, next) = hang_numeric_for_expression(
            ctx,
            fmt_symbol!(ctx, comma, ",", shape),
            comments,
            next,
            shape,
        );
        (previous, comma, next)
    } else {
        (
            previous,
            fmt_symbol!(ctx, comma, ", ", shape),
            format_expression(ctx, next, shape),
        )
    }
}

/// Format a NumericFor node
pub fn format_numeric_for(ctx: &Context, numeric_for: &NumericFor, shape: Shape) -> NumericFor {
    // Create trivia
    let leading_trivia = vec![create_indent_trivia(ctx, shape)];
    let trailing_trivia = vec![create_newline_trivia(ctx)];

    let mut for_token = fmt_symbol!(ctx, numeric_for.for_token(), "for ", shape);
    let mut index_variable = format_token_reference(ctx, numeric_for.index_variable(), shape);

    #[cfg(feature = "luau")]
    let mut type_specifier = numeric_for
        .type_specifier()
        .map(|type_specifier| format_type_specifier(ctx, type_specifier, shape));

    // Comments between `for` and the start expression, excluding those leading the start expression
    let mut start_comments: Vec<Token> =
        trivia_util::comments(numeric_for.for_token().trailing_trivia())
            .chain(trivia_util::comments(
                numeric_for.index_variable().trailing_trivia(),
            ))
            .collect();
    #[cfg(feature = "luau")]
    if let Some(type_specifier) = numeric_for.type_specifier() {
        start_comments.extend(trivia_util::comments(
            type_specifier.trailing_trivia().iter(),
        ));
    }
    start_comments.extend(trivia_util::comments(
        numeric_for.equal_token().leading_trivia(),
    ));
    start_comments.extend(trivia_util::comments(
        numeric_for.equal_token().trailing_trivia(),
    ));

    // TODO: Should we actually update the shape here?
    let (equal_token, start) = if start_comments
        .iter()
        .any(trivia_util::trivia_is_singleline_comment)
        || numeric_for
            .start()
            .has_leading_comments(CommentSearch::Single)
    {
        for_token = for_token.update_trailing_trivia(FormatTriviaType::Replace(vec![Token::new(
            TokenType::spaces(1),
        )]));
        index_variable = index_variable.update_trailing_trivia(FormatTriviaType::Replace(vec![]));
        #[cfg(feature = "luau")]
        {
            type_specifier = type_specifier.map(|type_specifier| {
                type_specifier.update_trailing_trivia(FormatTriviaType::Replace(vec![]))
            });
        }

        let (equal_token, start) = hang_numeric_for_expression(
            ctx,
            fmt_symbol!(ctx, numeric_for.equal_token(), "=", shape),
            start_comments,
            numeric_for.start(),
            shape,
        );
        (
            equal_token.update_leading_trivia(FormatTriviaType::Replace(vec![Token::new(
                TokenType::spaces(1),
            )])),
            start,
        )
    } else {
        (
            fmt_symbol!(ctx, numeric_for.equal_token(), " = ", shape),
            format_expression(ctx, numeric_for.start(), shape),
        )
    };
    let for_token =
        for_token.update_leading_trivia(FormatTriviaType::Append(leading_trivia.to_owned()));

    let (start, start_end_comma, end) = format_numeric_for_comma(
        ctx,
        start,
        numeric_for.start_end_comma(),
        numeric_for.end(),
        shape,
    );

    let (end, end_step_comma, step) = match (numeric_for.end_step_comma(), numeric_for.step()) {
        (Some(end_step_comma), Some(step)) => {
            let (end, end_step_comma, step) =
                format_numeric_for_comma(ctx, end, end_step_comma, step, shape);
            (end, Some(end_step_comma), Some(step))
        }
        (None, None) => (end, None, None),
        _ => unreachable!("Got numeric for end step comma with no step or vice versa"),
    };

    // A single-line comment before `do` would comment it out, so put `do` on its own line,
    // as for `while` and generic `for`
    let do_on_own_line = numeric_for
        .step()
        .unwrap_or(numeric_for.end())
        .has_trailing_comments(CommentSearch::Single)
        || numeric_for
            .do_token()
            .has_leading_comments(CommentSearch::Single);

    let (end, step) = match (do_on_own_line, step) {
        (true, Some(step)) => (
            end,
            Some(step.update_trailing_trivia(FormatTriviaType::Append(vec![
                create_newline_trivia(ctx),
            ]))),
        ),
        (true, None) => (
            end.update_trailing_trivia(FormatTriviaType::Append(vec![create_newline_trivia(ctx)])),
            None,
        ),
        (false, step) => (end, step),
    };

    let do_token = match do_on_own_line {
        true => format_end_token(
            ctx,
            numeric_for.do_token(),
            EndTokenType::IndentComments,
            shape,
        )
        .update_leading_trivia(FormatTriviaType::Append(leading_trivia.to_owned())),
        false => fmt_symbol!(ctx, numeric_for.do_token(), " do", shape),
    }
    .update_trailing_trivia(FormatTriviaType::Append(trailing_trivia.to_owned()));
    let block_shape = shape.reset().increment_block_indent();
    let block = format_block(ctx, numeric_for.block(), block_shape);
    let end_token = format_end_token(
        ctx,
        numeric_for.end_token(),
        EndTokenType::IndentComments,
        shape,
    )
    .update_trivia(
        FormatTriviaType::Append(leading_trivia),
        FormatTriviaType::Append(trailing_trivia),
    );

    let numeric_for = numeric_for.to_owned();
    #[cfg(feature = "luau")]
    let numeric_for = numeric_for.with_type_specifier(type_specifier);

    numeric_for
        .with_for_token(for_token)
        .with_index_variable(index_variable)
        .with_equal_token(equal_token)
        .with_start(start)
        .with_start_end_comma(start_end_comma)
        .with_end(end)
        .with_end_step_comma(end_step_comma)
        .with_step(step)
        .with_do_token(do_token)
        .with_block(block)
        .with_end_token(end_token)
}

/// Format a Repeat node
pub fn format_repeat_block(ctx: &Context, repeat_block: &Repeat, shape: Shape) -> Repeat {
    // Calculate trivia
    let leading_trivia = vec![create_indent_trivia(ctx, shape)];
    let trailing_trivia = vec![create_newline_trivia(ctx)];

    let repeat_token = fmt_symbol!(ctx, repeat_block.repeat_token(), "repeat", shape)
        .update_trivia(
            FormatTriviaType::Append(leading_trivia.to_owned()),
            FormatTriviaType::Append(trailing_trivia.to_owned()),
        );
    let block_shape = shape.reset().increment_block_indent();
    let block = format_block(ctx, repeat_block.block(), block_shape);

    // Remove parentheses around the condition
    let condition = remove_condition_parentheses(repeat_block.until().to_owned());

    // A single-line comment after `until` would comment out the condition, so put the condition on its own line
    let condition_on_own_line = repeat_block
        .until_token()
        .has_trailing_comments(CommentSearch::Single)
        || condition.has_leading_comments(CommentSearch::Single);

    let until_token = match condition_on_own_line {
        true => fmt_symbol!(ctx, repeat_block.until_token(), "until", shape)
            .update_trailing_trivia(FormatTriviaType::Append(vec![create_newline_trivia(ctx)])),
        false => fmt_symbol!(ctx, repeat_block.until_token(), "until ", shape),
    }
    .update_leading_trivia(FormatTriviaType::Append(leading_trivia));

    // The shape at the start of the condition
    let shape = match condition_on_own_line {
        true => shape.reset().increment_additional_indent(),
        false => shape + 6, // 6 = "until "
    };

    // Determine if we need to hang the condition
    let singleline_shape = shape + strip_trivia(&condition).to_string().len();
    let require_multiline_expression =
        singleline_shape.over_budget() || condition.has_inline_comments();

    let until = match require_multiline_expression {
        true => {
            let shape = shape.increment_additional_indent();
            hang_expression_trailing_newline(ctx, &condition, shape, None)
        }
        false => format_expression(ctx, &condition, shape)
            .update_trailing_trivia(FormatTriviaType::Append(trailing_trivia)),
    };
    let until = match condition_on_own_line {
        true => indent_expression_with_leading_comments(ctx, &until, shape),
        false => until,
    };

    repeat_block
        .to_owned()
        .with_repeat_token(repeat_token)
        .with_block(block)
        .with_until_token(until_token)
        .with_until(until)
}

/// Format a While node
pub fn format_while_block(ctx: &Context, while_block: &While, shape: Shape) -> While {
    // Calculate trivia
    let leading_trivia = vec![create_indent_trivia(ctx, shape)];
    let trailing_trivia = vec![create_newline_trivia(ctx)];

    // Remove parentheses around the condition
    let condition = remove_condition_parentheses(while_block.condition().to_owned());

    // Format the `local <name> =` binding (`while local` / `while const`), if present
    #[cfg(feature = "luau")]
    let binding_has_comments = while_block
        .binding()
        .is_some_and(trivia_util::contains_comments);
    #[cfg(not(feature = "luau"))]
    let binding_has_comments = false;
    #[cfg(feature = "luau")]
    let binding = while_block
        .binding()
        .map(|binding| format_if_condition_binding(ctx, binding, shape));
    #[cfg(feature = "luau")]
    let binding_width = binding.as_ref().map_or(0, if_condition_binding_width);
    #[cfg(not(feature = "luau"))]
    let binding_width = 0;

    let singleline_while_token = fmt_symbol!(ctx, while_block.while_token(), "while ", shape);
    let singleline_condition = format_expression(ctx, &condition, shape + 6 + binding_width);
    let singleline_do_token = fmt_symbol!(ctx, while_block.do_token(), " do", shape);

    // Determine if we need to hang the condition
    let singleline_shape =
        shape + (6 + 3 + binding_width + strip_trivia(&singleline_condition).to_string().len()); // 6 = "while ", 3 = " do"
    let require_multiline_expression = singleline_shape.over_budget()
        || while_block
            .while_token()
            .has_trailing_comments(CommentSearch::All)
        || while_block
            .do_token()
            .has_leading_comments(CommentSearch::All)
        || binding_has_comments
        || trivia_util::contains_comments(&condition);

    // When multilining with a binding, the binding stays on the `while` line and the condition
    // hangs below it, so the newline goes after the binding rather than after `while`.
    #[cfg(feature = "luau")]
    let while_token_has_comments = while_block
        .while_token()
        .has_trailing_comments(CommentSearch::All);
    #[cfg(not(feature = "luau"))]
    let while_token_has_comments = false;

    #[cfg(feature = "luau")]
    let hang_condition = require_multiline_expression
        && (binding.is_none()
            || singleline_shape.over_budget()
            || binding_has_comments
            || trivia_util::contains_comments(&condition));
    #[cfg(not(feature = "luau"))]
    let hang_condition = require_multiline_expression;

    #[cfg(feature = "luau")]
    let binding = binding.map(|binding| {
        hang_if_condition_binding(
            ctx,
            binding,
            shape,
            hang_condition,
            while_token_has_comments,
        )
    });

    #[cfg(feature = "luau")]
    let has_binding = binding.is_some();
    #[cfg(not(feature = "luau"))]
    let has_binding = false;

    let while_token = if require_multiline_expression && (!has_binding || while_token_has_comments)
    {
        fmt_symbol!(ctx, while_block.while_token(), "while", shape)
            .update_trailing_trivia(FormatTriviaType::Append(vec![create_newline_trivia(ctx)]))
    } else {
        singleline_while_token
    }
    .update_leading_trivia(FormatTriviaType::Append(leading_trivia.to_owned()));

    let condition = match hang_condition {
        true => {
            let shape = shape.reset().increment_additional_indent();
            hang_expression_trailing_newline(ctx, &condition, shape, None).update_leading_trivia(
                FormatTriviaType::Append(vec![create_indent_trivia(ctx, shape)]),
            )
        }
        false if require_multiline_expression => singleline_condition
            .update_trailing_trivia(FormatTriviaType::Append(vec![create_newline_trivia(ctx)])),
        false => singleline_condition,
    };

    let do_token = match require_multiline_expression {
        true => format_end_token(
            ctx,
            while_block.do_token(),
            EndTokenType::IndentComments,
            shape,
        )
        .update_leading_trivia(FormatTriviaType::Append(leading_trivia.to_owned())),
        false => singleline_do_token,
    }
    .update_trailing_trivia(FormatTriviaType::Append(trailing_trivia.to_owned()));

    let block_shape = shape.reset().increment_block_indent();
    let block = format_block(ctx, while_block.block(), block_shape);

    let end_token = format_end_token(
        ctx,
        while_block.end_token(),
        EndTokenType::IndentComments,
        shape,
    )
    .update_trivia(
        FormatTriviaType::Append(leading_trivia),
        FormatTriviaType::Append(trailing_trivia),
    );

    let while_block = while_block
        .to_owned()
        .with_while_token(while_token)
        .with_condition(condition)
        .with_do_token(do_token)
        .with_block(block)
        .with_end_token(end_token);

    #[cfg(feature = "luau")]
    let while_block = while_block.with_binding(binding);

    while_block
}

/// Wrapper around `format_function_call`, but also handles adding the trivia around the function call.
/// This can't be done in the original function, as function calls are not always statements, but can also be
/// in expressions.
pub fn format_function_call_stmt(
    ctx: &Context,
    function_call: &FunctionCall,
    shape: Shape,
) -> FunctionCall {
    // Calculate trivia
    let leading_trivia = vec![create_indent_trivia(ctx, shape)];
    let trailing_trivia = vec![create_newline_trivia(ctx)];

    format_function_call(ctx, function_call, shape).update_trivia(
        FormatTriviaType::Append(leading_trivia),
        FormatTriviaType::Append(trailing_trivia),
    )
}

/// Functions which are used to only format a block within a statement
/// These are used for range formatting
pub(crate) mod stmt_block {
    use crate::{context::Context, formatters::block::format_block, shape::Shape};
    #[cfg(feature = "luau")]
    use full_moon::ast::luau::TypeFunction;
    use full_moon::ast::{
        Call, Expression, Field, FunctionArgs, FunctionCall, Index, Prefix, Stmt, Suffix,
        TableConstructor,
    };

    fn format_table_constructor_block(
        ctx: &Context,
        table_constructor: &TableConstructor,
        shape: Shape,
    ) -> TableConstructor {
        // Fields of a multiline table are indented one level deeper than the table itself
        let shape = shape.increment_block_indent();
        let fields = table_constructor
            .fields()
            .pairs()
            .map(|pair| {
                pair.to_owned().map(|field| match field {
                    Field::ExpressionKey {
                        brackets,
                        key,
                        equal,
                        value,
                    } => Field::ExpressionKey {
                        brackets,
                        key: Box::new(format_expression_block(ctx, &key, shape)),
                        equal,
                        value: Box::new(format_expression_block(ctx, &value, shape)),
                    },
                    Field::NameKey { key, equal, value } => Field::NameKey {
                        key,
                        equal,
                        value: Box::new(format_expression_block(ctx, &value, shape)),
                    },
                    #[cfg(feature = "cfxlua")]
                    Field::SetConstructor { dot, name } => Field::SetConstructor { dot, name },
                    Field::NoKey(expression) => {
                        Field::NoKey(format_expression_block(ctx, &expression, shape))
                    }
                    other => panic!("unknown node {:?}", other),
                })
            })
            .collect();

        table_constructor.to_owned().with_fields(fields)
    }

    fn format_function_args_block(
        ctx: &Context,
        function_args: &FunctionArgs,
        shape: Shape,
    ) -> FunctionArgs {
        match function_args {
            FunctionArgs::Parentheses {
                parentheses,
                arguments,
            } => FunctionArgs::Parentheses {
                parentheses: parentheses.to_owned(),
                arguments: arguments
                    .pairs()
                    .map(|pair| {
                        pair.to_owned()
                            .map(|expression| format_expression_block(ctx, &expression, shape))
                    })
                    .collect(),
            },
            FunctionArgs::TableConstructor(table_constructor) => {
                FunctionArgs::TableConstructor(Box::new(format_table_constructor_block(
                    ctx,
                    table_constructor,
                    shape,
                )))
            }
            _ => function_args.to_owned(),
        }
    }

    fn format_function_call_block(
        ctx: &Context,
        function_call: &FunctionCall,
        shape: Shape,
    ) -> FunctionCall {
        let prefix = match function_call.prefix() {
            Prefix::Expression(expression) => {
                Prefix::Expression(Box::new(format_expression_block(ctx, expression, shape)))
            }
            Prefix::Name(name) => Prefix::Name(name.to_owned()),
            other => panic!("unknown node {:?}", other),
        };

        let suffixes = function_call
            .suffixes()
            .map(|suffix| match suffix {
                Suffix::Call(call) => Suffix::Call(match call {
                    Call::AnonymousCall(function_args) => Call::AnonymousCall(Box::new(
                        format_function_args_block(ctx, function_args, shape),
                    )),
                    Call::MethodCall(method_call) => {
                        let args = format_function_args_block(ctx, method_call.args(), shape);
                        Call::MethodCall(Box::new(method_call.as_ref().to_owned().with_args(args)))
                    }
                    other => panic!("unknown node {:?}", other),
                }),
                Suffix::Index(index) => Suffix::Index(match index {
                    Index::Brackets {
                        brackets,
                        expression,
                    } => Index::Brackets {
                        brackets: brackets.to_owned(),
                        expression: Box::new(format_expression_block(ctx, expression, shape)),
                    },
                    _ => index.to_owned(),
                }),
                #[cfg(feature = "luau")]
                Suffix::TypeInstantiation(type_instantiation) => {
                    Suffix::TypeInstantiation(type_instantiation.to_owned())
                }
                other => panic!("unknown node {:?}", other),
            })
            .collect();

        function_call
            .to_owned()
            .with_prefix(prefix)
            .with_suffixes(suffixes)
    }

    #[cfg(feature = "luau")]
    fn format_type_function_block(
        ctx: &Context,
        type_function: &TypeFunction,
        shape: Shape,
    ) -> TypeFunction {
        let block = format_block(ctx, type_function.function_body().block(), shape);
        let body = type_function.function_body().to_owned().with_block(block);
        type_function.to_owned().with_function_body(body)
    }

    /// Only formats a block within an expression
    pub fn format_expression_block(
        ctx: &Context,
        expression: &Expression,
        shape: Shape,
    ) -> Expression {
        match expression {
            Expression::BinaryOperator { lhs, binop, rhs } => Expression::BinaryOperator {
                lhs: Box::new(format_expression_block(ctx, lhs, shape)),
                binop: binop.to_owned(),
                rhs: Box::new(format_expression_block(ctx, rhs, shape)),
            },
            Expression::Parentheses {
                contained,
                expression,
            } => Expression::Parentheses {
                contained: contained.to_owned(),
                expression: Box::new(format_expression_block(ctx, expression, shape)),
            },
            Expression::UnaryOperator { unop, expression } => Expression::UnaryOperator {
                unop: unop.to_owned(),
                expression: Box::new(format_expression_block(ctx, expression, shape)),
            },
            Expression::Function(anonymous_function) => {
                let block = format_block(ctx, anonymous_function.body().block(), shape);
                let body = anonymous_function.body().clone().with_block(block);
                Expression::Function(Box::new(anonymous_function.clone().with_body(body)))
            }
            Expression::FunctionCall(function_call) => {
                Expression::FunctionCall(format_function_call_block(ctx, function_call, shape))
            }
            Expression::TableConstructor(table_constructor) => {
                Expression::TableConstructor(Box::new(format_table_constructor_block(
                    ctx,
                    table_constructor,
                    shape,
                )))
            }
            #[cfg(feature = "luau")]
            Expression::TypeAssertion {
                expression,
                type_assertion,
            } => Expression::TypeAssertion {
                expression: Box::new(format_expression_block(ctx, expression, shape)),
                type_assertion: type_assertion.to_owned(),
            },
            // TODO: var?
            value => value.to_owned(),
        }
    }

    /// Only formats a block within the statement
    pub(crate) fn format_stmt_block(ctx: &Context, stmt: &Stmt, shape: Shape) -> Stmt {
        let block_shape = shape.reset().increment_block_indent();

        // TODO: Assignment, FunctionCall, LocalAssignment is funky
        match stmt {
            Stmt::Assignment(assignment) => {
                // TODO: var?
                let expressions = assignment
                    .expressions()
                    .pairs()
                    .map(|pair| {
                        pair.to_owned().map(|expression| {
                            format_expression_block(ctx, &expression, block_shape)
                        })
                    })
                    .collect();

                Stmt::Assignment(assignment.to_owned().with_expressions(expressions))
            }
            Stmt::Do(do_block) => {
                let block = format_block(ctx, do_block.block(), block_shape);
                Stmt::Do(Box::new(do_block.to_owned().with_block(block)))
            }
            Stmt::FunctionCall(function_call) => {
                Stmt::FunctionCall(format_function_call_block(ctx, function_call, block_shape))
            }
            Stmt::FunctionDeclaration(function_declaration) => {
                let block = format_block(ctx, function_declaration.body().block(), block_shape);
                let body = function_declaration.body().to_owned().with_block(block);
                Stmt::FunctionDeclaration(Box::new(function_declaration.to_owned().with_body(body)))
            }
            Stmt::GenericFor(generic_for) => {
                let block = format_block(ctx, generic_for.block(), block_shape);
                Stmt::GenericFor(Box::new(generic_for.to_owned().with_block(block)))
            }
            Stmt::If(if_block) => {
                let block = format_block(ctx, if_block.block(), block_shape);
                let else_if = if_block.else_if().map(|else_ifs| {
                    else_ifs
                        .iter()
                        .map(|else_if| {
                            else_if.to_owned().with_block(format_block(
                                ctx,
                                else_if.block(),
                                block_shape,
                            ))
                        })
                        .collect()
                });
                let else_block = if_block
                    .else_block()
                    .map(|block| format_block(ctx, block, block_shape));

                Stmt::If(Box::new(
                    if_block
                        .to_owned()
                        .with_block(block)
                        .with_else_if(else_if)
                        .with_else(else_block),
                ))
            }
            Stmt::LocalAssignment(assignment) => {
                let expressions = assignment
                    .expressions()
                    .pairs()
                    .map(|pair| {
                        pair.to_owned().map(|expression| {
                            format_expression_block(ctx, &expression, block_shape)
                        })
                    })
                    .collect();

                Stmt::LocalAssignment(assignment.to_owned().with_expressions(expressions))
            }
            Stmt::LocalFunction(local_function) => {
                let block = format_block(ctx, local_function.body().block(), block_shape);
                let body = local_function.body().to_owned().with_block(block);
                Stmt::LocalFunction(Box::new(local_function.to_owned().with_body(body)))
            }
            Stmt::NumericFor(numeric_for) => {
                let block = format_block(ctx, numeric_for.block(), block_shape);
                Stmt::NumericFor(Box::new(numeric_for.to_owned().with_block(block)))
            }
            Stmt::Repeat(repeat) => {
                let block = format_block(ctx, repeat.block(), block_shape);
                Stmt::Repeat(Box::new(repeat.to_owned().with_block(block)))
            }
            Stmt::While(while_block) => {
                let block = format_block(ctx, while_block.block(), block_shape);
                Stmt::While(Box::new(while_block.to_owned().with_block(block)))
            }
            #[cfg(any(feature = "luau", feature = "cfxlua"))]
            Stmt::CompoundAssignment(compound_assignment) => {
                let rhs = format_expression_block(ctx, compound_assignment.rhs(), block_shape);
                Stmt::CompoundAssignment(Box::new(compound_assignment.to_owned().with_rhs(rhs)))
            }
            #[cfg(feature = "luau")]
            Stmt::ConstAssignment(const_assignment) => {
                let expressions = const_assignment
                    .expressions()
                    .pairs()
                    .map(|pair| {
                        pair.to_owned().map(|expression| {
                            format_expression_block(ctx, &expression, block_shape)
                        })
                    })
                    .collect();
                Stmt::ConstAssignment(const_assignment.to_owned().with_expressions(expressions))
            }
            #[cfg(feature = "luau")]
            Stmt::ConstFunction(const_function) => {
                let block = format_block(ctx, const_function.body().block(), block_shape);
                let body = const_function.body().to_owned().with_block(block);
                Stmt::ConstFunction(Box::new(const_function.to_owned().with_body(body)))
            }
            #[cfg(feature = "luau")]
            Stmt::ExportedTypeDeclaration(node) => Stmt::ExportedTypeDeclaration(node.to_owned()),
            #[cfg(feature = "luau")]
            Stmt::TypeDeclaration(node) => Stmt::TypeDeclaration(node.to_owned()),
            #[cfg(feature = "luau")]
            Stmt::ExportedTypeFunction(exported_type_function) => {
                let type_function = format_type_function_block(
                    ctx,
                    exported_type_function.type_function(),
                    block_shape,
                );
                Stmt::ExportedTypeFunction(Box::new(
                    exported_type_function
                        .to_owned()
                        .with_type_function(type_function),
                ))
            }
            #[cfg(feature = "luau")]
            Stmt::TypeFunction(type_function) => Stmt::TypeFunction(Box::new(
                format_type_function_block(ctx, type_function, block_shape),
            )),
            #[cfg(any(feature = "lua52", feature = "luajit"))]
            Stmt::Goto(node) => Stmt::Goto(node.to_owned()),
            #[cfg(any(feature = "lua52", feature = "luajit"))]
            Stmt::Label(node) => Stmt::Label(node.to_owned()),
            other => panic!("unknown node {:?}", other),
        }
    }
}

pub fn format_stmt(ctx: &Context, stmt: &Stmt, shape: Shape) -> Stmt {
    let should_format = ctx.should_format_node(stmt);

    if let FormatNode::Skip = should_format {
        return stmt.to_owned();
    } else if let FormatNode::NotInRange = should_format {
        return stmt_block::format_stmt_block(ctx, stmt, shape);
    }

    fmt_stmt!(ctx, stmt, shape, {
        Assignment = format_assignment,
        Do = format_do_block,
        FunctionCall = format_function_call_stmt,
        FunctionDeclaration = format_function_declaration,
        GenericFor = format_generic_for,
        If = format_if,
        LocalAssignment = format_local_assignment,
        LocalFunction = format_local_function,
        NumericFor = format_numeric_for,
        Repeat = format_repeat_block,
        While = format_while_block,
        #[cfg(any(feature = "luau", feature = "cfxlua"))] CompoundAssignment = format_compound_assignment,
        #[cfg(feature = "luau")] ConstAssignment = format_const_assignment,
        #[cfg(feature = "luau")] ConstFunction = format_const_function,
        #[cfg(feature = "luau")] ExportedTypeDeclaration = format_exported_type_declaration,
        #[cfg(feature = "luau")] TypeDeclaration = format_type_declaration_stmt,
        #[cfg(feature = "luau")] ExportedTypeFunction = format_exported_type_function,
        #[cfg(feature = "luau")] TypeFunction = format_type_function_stmt,
        #[cfg(any(feature = "lua52", feature = "luajit"))] Goto = format_goto,
        #[cfg(any(feature = "lua52", feature = "luajit"))] Label = format_label,
    })
}

pub fn format_stmt_no_trivia(ctx: &Context, stmt: &Stmt, shape: Shape) -> Stmt {
    assert!(
        matches!(ctx.should_format_node(stmt), FormatNode::Normal),
        "!FormatNode::None for format_stmt_no_trivia"
    );

    match stmt {
        Stmt::LocalAssignment(stmt) => {
            Stmt::LocalAssignment(format_local_assignment_no_trivia(ctx, stmt, shape))
        }
        Stmt::Assignment(stmt) => Stmt::Assignment(format_assignment_no_trivia(ctx, stmt, shape)),
        Stmt::FunctionCall(stmt) => Stmt::FunctionCall(format_function_call(ctx, stmt, shape)),
        #[cfg(any(feature = "lua52", feature = "luajit"))]
        Stmt::Goto(goto) => Stmt::Goto(format_goto_no_trivia(ctx, goto, shape)),
        _ => unreachable!("format_stmt_no_trivia: node != assignment/function call/goto"),
    }
}
