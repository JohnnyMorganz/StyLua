//! Sort Requires CodeMod
//! This is an optional extension which will firstly sort all requires within a file before formatting the file
//!
//! The following assumptions are made when using this codemod:
//! - All requires are pure and have no side effects: resorting the requires is not an issue
//! - Only requires at the top level block are to be sorted
//! - Requires are of the form `local NAME = require(REQUIRE)` or, in Luau,
//!   `const NAME = require(REQUIRE)`, with only a single require per assignment
//!
//! Requires sorting works in the following way:
//! - We group consecutive requires into a "block".
//!   If we hit a line which is a non-require or empty, we close the old block and start a new one.
//! - Requires are sorted only within their block.
//!   This allows us to solve the assumption of depending on local variables
//!   (if there is a local variable in between requires, it would split them into two separate blocks,
//!   so a require will always be after any local variable it uses)
//! - A require which rebinds `require` itself (e.g. `local require = require(...)`) is not sorted:
//!   the requires after it call the new local, so it stays in place and splits the block,
//!   keeping those requires below it.
//! - Blocks remain in-place in the file.
//! - Two requires in a block keep their original order if one of them uses the name the other
//!   declares (e.g. `local Paths = require(...)` followed by `local Alpha = require(Paths.Alpha)`),
//!   or if both declare the same name.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet},
};

use full_moon::{
    ast::{punctuated::Punctuated, Ast, Block, Call, Expression, Prefix, Stmt, Suffix},
    node::Node,
    tokenizer::{Symbol, TokenReference, TokenType},
};

use crate::{
    context::{Context, FormatNode},
    formatters::trivia::{FormatTriviaType, UpdateLeadingTrivia},
};

fn extract_identifier_from_token(token: &TokenReference) -> Option<String> {
    match token.token_type() {
        TokenType::Identifier { identifier } => Some(identifier.to_string()),
        _ => None,
    }
}

fn get_expression_kind(expression: &Expression) -> Option<GroupKind> {
    match expression {
        Expression::FunctionCall(function_call) => {
            let Prefix::Name(token) = function_call.prefix() else {
                return None;
            };
            let name = extract_identifier_from_token(token)?;

            if name == "require" {
                Some(GroupKind::Require)
            } else if name == "game" {
                let Some(Suffix::Call(Call::MethodCall(method_call))) =
                    function_call.suffixes().next()
                else {
                    return None;
                };
                let name = extract_identifier_from_token(method_call.name())?;
                if name == "GetService" {
                    Some(GroupKind::GetService)
                } else {
                    None
                }
            } else {
                None
            }
        }
        #[cfg(feature = "luau")]
        Expression::TypeAssertion { expression, .. } => get_expression_kind(expression),
        _ => None,
    }
}

type StmtSemicolon = (Stmt, Option<TokenReference>);

fn get_sortable_assignment_parts(
    names: &Punctuated<TokenReference>,
    expressions: &Punctuated<Expression>,
) -> Option<(String, GroupKind, usize)> {
    if names.len() != 1 || expressions.len() != 1 {
        return None;
    }

    let name = names.iter().next().unwrap();
    let expression = expressions.iter().next().unwrap();
    let expression_kind = get_expression_kind(expression)?;
    let variable_name =
        extract_identifier_from_token(name).expect("require is stored as non-identifier");
    // `local require = require(...)` rebinds the function that the following requires call.
    // Moving it within its block would change which `require` they use, so it is not sortable.
    if expression_kind == GroupKind::Require && variable_name == "require" {
        return None;
    }
    let current_line = name.start_position().unwrap().line();

    Some((variable_name, expression_kind, current_line))
}

fn get_sortable_assignment(stmt: &StmtSemicolon) -> Option<(String, GroupKind, usize)> {
    match &stmt.0 {
        Stmt::LocalAssignment(node) => {
            get_sortable_assignment_parts(node.names(), node.expressions())
        }
        #[cfg(feature = "luau")]
        Stmt::ConstAssignment(node) => {
            get_sortable_assignment_parts(node.names(), node.expressions())
        }
        _ => None,
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum GroupKind {
    Require,
    GetService,
}

enum BlockPartition {
    RequiresGroup(GroupKind, Vec<(String, StmtSemicolon)>),
    Other(Vec<StmtSemicolon>),
}

/// The names used by the expression of a sortable assignment. Field and method names
/// (the `bar` in `foo.bar` and `foo:bar()`) are not uses of a variable, so they are skipped.
fn get_referenced_names(stmt: &StmtSemicolon) -> HashSet<String> {
    let expressions = match &stmt.0 {
        Stmt::LocalAssignment(node) => node.expressions(),
        #[cfg(feature = "luau")]
        Stmt::ConstAssignment(node) => node.expressions(),
        _ => unreachable!("only assignments are sortable"),
    };

    let mut names = HashSet::new();
    let mut after_index = false;
    for token in expressions.tokens() {
        if token.token_type().is_trivia() {
            continue;
        }
        if !after_index {
            names.extend(extract_identifier_from_token(token));
        }
        after_index = matches!(
            token.token_type(),
            TokenType::Symbol {
                symbol: Symbol::Dot | Symbol::Colon
            }
        );
    }
    names
}

/// Sorts a block of requires by name, without moving a line past another line that declares
/// or uses its name.
fn sort_block(list: Vec<(String, StmtSemicolon)>) -> Vec<(String, StmtSemicolon)> {
    let mut declarations: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, (name, _)) in list.iter().enumerate() {
        declarations.entry(name).or_default().push(index);
    }

    // `later_lines[i]` must stay below line `i`, and `lines_above[i]` counts the lines which
    // still have to be placed before line `i` can be
    let mut later_lines = vec![Vec::new(); list.len()];
    let mut lines_above = vec![0; list.len()];
    for (index, (name, stmt)) in list.iter().enumerate() {
        let mut names = get_referenced_names(stmt);
        names.insert(name.clone());

        for name in names {
            for &other in declarations.get(name.as_str()).into_iter().flatten() {
                if other != index {
                    later_lines[index.min(other)].push(index.max(other));
                    lines_above[index.max(other)] += 1;
                }
            }
        }
    }

    // Repeatedly take the alphabetically first line that is free to be placed
    let mut available: BinaryHeap<_> = (0..list.len())
        .filter(|&index| lines_above[index] == 0)
        .map(|index| Reverse((&list[index].0, index)))
        .collect();
    let mut order = Vec::with_capacity(list.len());
    while let Some(Reverse((_, index))) = available.pop() {
        order.push(index);
        for &later in &later_lines[index] {
            lines_above[later] -= 1;
            if lines_above[later] == 0 {
                available.push(Reverse((&list[later].0, later)));
            }
        }
    }

    order.into_iter().map(|index| list[index].clone()).collect()
}

fn partition_nodes_into_groups(block: &Block) -> Vec<BlockPartition> {
    let mut parts = Vec::new();

    for stmt in block.stmts_with_semicolon() {
        if let Some((variable_name, expression_kind, current_line)) = get_sortable_assignment(stmt)
        {
            // Check if we need to start a new block:
            // Either, the parts list is empty, the last part was a BlockPartition::Other,
            // the last part group was a different kind, or,
            // there is > 1 line in between the previous require and this one
            let create_new_block = match parts.last() {
                None => true,
                Some(BlockPartition::Other(_)) => true,
                Some(BlockPartition::RequiresGroup(other_kind, _))
                    if *other_kind != expression_kind =>
                {
                    true
                }
                Some(BlockPartition::RequiresGroup(_, list)) => {
                    let previous_require = list.last().expect("unreachable!: empty require group");
                    let position = previous_require
                        .1
                        .end_position()
                        .expect("unreachable!: previous require stmt has no end position");

                    let previous_require_line = position.line();
                    current_line - previous_require_line > 1
                }
            };

            if create_new_block {
                parts.push(BlockPartition::RequiresGroup(expression_kind, Vec::new()))
            }

            match parts.last_mut() {
                Some(BlockPartition::RequiresGroup(_, map)) => {
                    map.push((variable_name, stmt.clone()))
                }
                _ => unreachable!(),
            };

            continue;
        }

        // Handle as a non-require
        if parts.is_empty() {
            parts.push(BlockPartition::Other(Vec::new()))
        } else if let Some(BlockPartition::RequiresGroup(_, _)) = parts.last() {
            parts.push(BlockPartition::Other(Vec::new()))
        }

        match parts.last_mut() {
            Some(BlockPartition::Other(list)) => list.push(stmt.clone()),
            _ => unreachable!(),
        }
    }

    parts
}

pub(crate) fn sort_requires(ctx: &Context, input_ast: Ast) -> Ast {
    let block = input_ast.nodes();

    // Find all `local NAME = require(EXPR)` and Luau `const NAME = require(EXPR)` lines
    let parts = partition_nodes_into_groups(block);

    // If there is only one non-require partition, or no partitions at all
    // then just return the original AST
    match parts.last() {
        Some(BlockPartition::Other(_)) if parts.len() == 1 => return input_ast,
        None => return input_ast,
        _ => (),
    };

    // Reconstruct the AST with sorted require groups
    let mut stmts: Vec<StmtSemicolon> = Vec::new();
    for part in parts {
        match part {
            BlockPartition::RequiresGroup(_, mut list) => {
                // If any of the block is ignored, then ignore the whole thing
                if list
                    .iter()
                    .any(|(_, stmt)| !matches!(ctx.should_format_node(stmt), FormatNode::Normal))
                {
                    stmts.extend(list.iter().map(|x| x.1.clone()));
                    continue;
                }

                // Get the leading trivia of the first statement in the list, as that will be what
                // is appended to the new statement
                let leading_trivia = match list.first_mut() {
                    Some((_, (stmt, _))) => {
                        let leading_trivia = stmt
                            .tokens()
                            .next()
                            .expect("stmt has no tokens")
                            .leading_trivia()
                            .cloned()
                            .collect();

                        // Replace the trivia
                        *stmt = stmt.update_leading_trivia(FormatTriviaType::Replace(vec![]));

                        leading_trivia
                    }
                    _ => unreachable!(),
                };

                // Sort our list of requires
                let mut list = sort_block(list);

                // Mutate the first element with our leading trivia
                match list.first_mut() {
                    Some((_, (stmt, _))) => {
                        *stmt =
                            stmt.update_leading_trivia(FormatTriviaType::Replace(leading_trivia))
                    }
                    _ => unreachable!(),
                };

                // Add to the list of stmts
                stmts.extend(list.iter().map(|x| x.1.clone()))
            }
            BlockPartition::Other(mut list) => stmts.append(&mut list),
        };
    }

    let block = block.clone().with_stmts(stmts);
    input_ast.with_nodes(block).update_positions()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extract_test_expression(ast: &Ast) -> &Expression {
        let stmt = ast.nodes().stmts().next().unwrap();
        match stmt {
            Stmt::LocalAssignment(local_assignment) => {
                local_assignment.expressions().iter().next().unwrap()
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn fail_extracting_non_identifier_token() {
        let token = TokenReference::symbol("return").unwrap();
        assert!(extract_identifier_from_token(&token).is_none());
    }

    #[test]
    fn get_expression_kind_require_stmt() {
        let ast = full_moon::parse("local NAME = require(EXPR)").unwrap();
        let expression = extract_test_expression(&ast);

        assert_eq!(get_expression_kind(expression), Some(GroupKind::Require));
    }

    #[test]
    fn get_expression_kind_get_service() {
        let ast = full_moon::parse("local NAME = game:GetService(EXPR)").unwrap();
        let expression = extract_test_expression(&ast);

        assert_eq!(get_expression_kind(expression), Some(GroupKind::GetService));
    }

    #[test]
    fn get_expression_kind_other_1() {
        let ast = full_moon::parse("local NAME = testing").unwrap();
        let expression = extract_test_expression(&ast);

        assert_eq!(get_expression_kind(expression), None);
    }

    #[test]
    fn get_expression_kind_other_2() {
        let ast = full_moon::parse("local NAME = game").unwrap();
        let expression = extract_test_expression(&ast);

        assert_eq!(get_expression_kind(expression), None);
    }

    #[test]
    fn get_expression_kind_other_3() {
        let ast = full_moon::parse("local NAME = game:FindFirstChild(EXPR)").unwrap();
        let expression = extract_test_expression(&ast);

        assert_eq!(get_expression_kind(expression), None);
    }

    #[test]
    fn get_expression_kind_other_4() {
        let ast = full_moon::parse("local NAME = game.Name").unwrap();
        let expression = extract_test_expression(&ast);

        assert_eq!(get_expression_kind(expression), None);
    }

    #[test]
    fn get_expression_kind_other_5() {
        let ast = full_moon::parse("local NAME = ('game'):GetService(EXPR)").unwrap();
        let expression = extract_test_expression(&ast);

        assert_eq!(get_expression_kind(expression), None);
    }

    #[test]
    fn get_expression_kind_other_6() {
        let ast = full_moon::parse("local NAME = 1 + 2").unwrap();
        let expression = extract_test_expression(&ast);

        assert_eq!(get_expression_kind(expression), None);
    }

    #[test]
    #[cfg(feature = "luau")]
    fn get_expression_kind_require_type_assertion() {
        let ast = full_moon::parse("local NAME = require(path) :: any").unwrap();
        let expression = extract_test_expression(&ast);

        assert_eq!(get_expression_kind(expression), Some(GroupKind::Require));
    }

    #[test]
    fn rebinding_require_is_not_sortable() {
        let ast = full_moon::parse("local require = require(EXPR)").unwrap();
        let stmt = ast.nodes().stmts_with_semicolon().next().unwrap();
        assert_eq!(get_sortable_assignment(stmt), None);

        let ast = full_moon::parse("local other = require(EXPR)").unwrap();
        let stmt = ast.nodes().stmts_with_semicolon().next().unwrap();
        assert!(get_sortable_assignment(stmt).is_some());
    }
}
