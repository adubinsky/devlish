//! Controlled English statements. Lower to the same nodes the admission,
//! lint, effect and bytecode passes already inspect.
use super::*;

pub(super) fn sentence(text: &str) -> &str {
    let text = text.trim();
    if strip_prefix_ci(text, "Import ").is_some() {
        return text;
    }
    text.strip_suffix('.').unwrap_or(text).trim_end()
}

fn name(text: &str) -> Option<String> {
    let text = text.trim();
    let result = sanitize_name(text);
    (!result.is_empty()
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | ' ' | '\'' | '’')))
    .then_some(result)
}

fn pair<'a>(text: &'a str, delim: &str) -> Option<(&'a str, &'a str)> {
    let (a, b) = split_once_ci_outside_quotes(text, delim)?;
    (!a.trim().is_empty() && !b.trim().is_empty()).then_some((a.trim(), b.trim()))
}

pub(super) fn record(
    lines: &[SourceLine],
    index: &mut usize,
) -> Result<Option<Statement>, CompileError> {
    let head = &lines[*index];
    let text = head.text.as_str();
    let error =
        |line: &SourceLine, msg: &str| CompileError::single(line.line_number, msg, &line.text);
    let target = if text.eq_ignore_ascii_case("Respond with:") {
        None
    } else if let Some(target) =
        strip_prefix_ci(text, "Create a record named ").and_then(|x| x.strip_suffix(':'))
    {
        Some(name(target).ok_or_else(|| error(head, "Expected a record name"))?)
    } else {
        return Ok(None);
    };
    *index += 1;
    let indent = lines.get(*index).map(|l| l.indent);
    let mut fields = Vec::new();
    let mut keys = HashSet::new();
    while let Some(line) = lines.get(*index).filter(|l| l.indent > head.indent) {
        if Some(line.indent) != indent {
            return Err(error(line, "Align all record fields"));
        }
        let (key, value) =
            pair(sentence(&line.text), ": ").ok_or_else(|| error(line, "Expected field: value"))?;
        let key = if key.starts_with('"') {
            serde_json::from_str::<String>(key)
                .map_err(|_| error(line, "Invalid quoted field name"))?
        } else {
            name(key).ok_or_else(|| error(line, "Invalid field name"))?
        };
        if key.is_empty() || !keys.insert(key.clone()) {
            return Err(error(line, "Empty or duplicate field name"));
        }
        if first_bracket_outside_quotes(value).is_some() {
            return Err(error(line, "Use a Devlish list expression"));
        }
        fields.push((key, parse_expression(value)));
        *index += 1;
    }
    if fields.is_empty() {
        return Err(error(head, "Expected at least one indented field"));
    }
    let value = Expression::RecordLiteral(fields);
    let kind = match target {
        Some(target) => StatementKind::Assignment { target, value },
        None => StatementKind::RespondWith { value },
    };
    Ok(Some(statement(head.line_number, text, kind)))
}

fn set(target: &str, value: Expression) -> Option<StatementKind> {
    Some(StatementKind::Assignment {
        target: name(target)?,
        value,
    })
}
fn binary(left: Expression, operator: BinaryOperator, right: Expression) -> Expression {
    Expression::Binary {
        left: Box::new(left),
        operator,
        right: Box::new(right),
    }
}
fn arithmetic(verb: &str, rest: &str) -> Option<StatementKind> {
    let (sep, op) = match verb {
        "subtract" => (" from ", BinaryOperator::Subtract),
        "multiply" => (" by ", BinaryOperator::Multiply),
        "divide" => (" by ", BinaryOperator::Divide),
        "add" => (" to ", BinaryOperator::NumericAdd),
        _ => return None,
    };
    let (args, dest) = pair(rest, " and save as ")?;
    let (a, b) = pair(args, sep)?;
    let (a, b) = if verb == "subtract" { (b, a) } else { (a, b) };
    set(dest, binary(parse_expression(a), op, parse_expression(b)))
}

fn append(rest: &str, number: usize, line: &str) -> Option<StatementKind> {
    let (value, dest) = pair(rest, " to ")?;
    if split_once_ci_outside_quotes(dest, " and save as ").is_some() {
        return None;
    }
    let unique = strip_suffix_ci(dest, " only if it is absent");
    if let Some(path) = strip_prefix_ci(dest, "file ") {
        if unique.is_some() || path.trim().is_empty() {
            return None;
        }
        return Some(StatementKind::FileWrite {
            value: parse_expression(value),
            path: parse_expression(path.trim()),
            mode: FileWriteMode::Append,
        });
    }
    if dest.eq_ignore_ascii_case("file") {
        return None;
    }
    let target = name(unique.unwrap_or(dest))?;
    let value = parse_expression(value);
    let append = StatementKind::Append {
        value: value.clone(),
        target: target.clone(),
    };
    if unique.is_none() {
        return Some(append);
    }
    // Skip this insertion without removing duplicates that were already present.
    Some(StatementKind::Branch {
        condition: Expression::IsIn {
            collection: Box::new(Expression::Variable(target)),
            value: Box::new(value),
        },
        then_statements: vec![],
        else_statements: vec![statement(number, line, append)],
    })
}

fn caller(rest: &str) -> Option<StatementKind> {
    let (subject, prompt) = if let Some((subject, p)) = pair(rest, " with prompt ") {
        let (prompt, tail) = quoted_prefix(p)?;
        if !tail.trim().is_empty() {
            return None;
        }
        (subject, prompt)
    } else {
        (rest, String::new())
    };
    let target = strip_suffix_ci(subject, " from the caller")?;
    let (target, source) = match strip_prefix_ci(target, "multiline ") {
        Some(t) => (t, InputSource::MultilinePrompt),
        None => (target, InputSource::Prompt),
    };
    Some(StatementKind::Input {
        target: name(target)?,
        prompt: Expression::Literal(json!(prompt)),
        source,
    })
}

fn send(rest: &str) -> Option<StatementKind> {
    let (request, dest) = pair(rest, " and save as ")?;
    let dest = name(dest)?;
    let (input, model, provider, expect_json) =
        if let Some(input) = strip_suffix_ci(request, " to JEV") {
            (input, None, Some("jev".into()), true)
        } else {
            let (request, expect_json) = match strip_suffix_ci(request, " expecting JSON") {
                Some(r) => (r, true),
                None => (request, false),
            };
            if let Some(input) = strip_suffix_ci(request, " to the model") {
                (input, None, None, expect_json)
            } else {
                let (input, id) = pair(request, " to the model ")?;
                let (id, tail) = quoted_prefix(id)?;
                if id.is_empty() || !tail.trim().is_empty() {
                    return None;
                }
                (input, Some(id), None, expect_json)
            }
        };
    if input.trim().is_empty() {
        return None;
    }
    Some(StatementKind::LlmComplete {
        prompt: parse_expression(input),
        dest,
        model,
        provider,
        expect_json,
    })
}

fn decision(action: &str, reason: &str) -> Option<StatementKind> {
    let (reason, tail) = quoted_prefix(reason)?;
    if reason.trim().is_empty() || !tail.trim().is_empty() {
        return None;
    }
    Some(StatementKind::RespondWith {
        value: Expression::RecordLiteral(vec![
            ("decision".into(), Expression::Literal(json!(action))),
            ("reason".into(), Expression::Literal(json!(reason))),
        ]),
    })
}

fn find(kind: ComprehensionKind, rest: &str) -> Option<StatementKind> {
    let (test, dest) = pair(rest, " and save as ")?;
    let (source, predicate) = pair(test, " where ")?;
    let (binding, list) = pair(source, " in ")?;
    let binding = name(binding)?;
    let mut value = where_comprehension(kind, list, predicate);
    if let Expression::Comprehension { binding: slot, .. } = &mut value {
        *slot = binding;
    }
    set(dest, value)
}

pub(super) fn member_condition(text: &str) -> Option<Expression> {
    let subject = strip_prefix_ci(text, "any ")?;
    let (binding, rest) = pair(subject, " in ")?;
    let (list, predicate) = pair(rest, " where ")?;
    Some(Expression::Comprehension {
        kind: ComprehensionKind::Any,
        binding: name(binding)?,
        list: Box::new(parse_expression(list)),
        accumulator: None,
        body: Box::new(parse_condition_expression(predicate)),
    })
}

fn read_cell(rest: &str) -> Option<StatementKind> {
    let (cell, tail) = quoted_prefix(rest)?;
    let (sheet, tail) = quoted_prefix(strip_prefix_ci(tail.trim(), "from worksheet ")?)?;
    let target = name(strip_prefix_ci(tail.trim(), "as ")?)?;
    if cell.trim().is_empty() || sheet.trim().is_empty() {
        return None;
    }
    Some(StatementKind::ReadXlsxCell {
        cell,
        sheet,
        target,
    })
}

// A literal catalog request still passes through RunTool, including argv checks.
fn catalog(rest: &str) -> Option<StatementKind> {
    let (id, tail) = quoted_prefix(rest)?;
    let (arguments, dest) = pair(tail.trim(), " and save as ")?;
    let argument = strip_prefix_ci(arguments, "with argument ")?;
    if id.is_empty() || argument.trim().is_empty() {
        return None;
    }
    Some(StatementKind::RunTool {
        request: Expression::RecordLiteral(vec![
            ("tool_id".into(), Expression::Literal(json!(id))),
            (
                "arguments".into(),
                Expression::ListLiteral(vec![parse_expression(argument)]),
            ),
        ]),
        dest: name(dest)?,
    })
}

fn round_down(rest: &str) -> Option<StatementKind> {
    let (input, dest) = pair(rest, " down to a whole number and save as ")?;
    let value = unary_builtin("to_number", input);
    set(
        dest,
        binary(
            value,
            BinaryOperator::IntDivide,
            Expression::Literal(json!(1)),
        ),
    )
}

pub(super) fn parse(line: &str, number: usize) -> Result<Option<Statement>, CompileError> {
    let lower = line.to_ascii_lowercase();
    let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
    let kind = match verb.to_ascii_lowercase().as_str() {
        "use" if lower.starts_with("use the operator") => None,
        "route" | "alias" | "write" | "extract" | "load" => None,
        "get" if !lower.contains(" from the caller") => None,
        "read" if lower.starts_with("read cell ") => read_cell(&line["Read cell ".len()..]),
        "run" if lower.starts_with("run catalog tool \"") => {
            catalog(&line["Run catalog tool ".len()..])
        }
        "create" if lower.starts_with("create an empty list named ") => set(
            &line["Create an empty list named ".len()..],
            Expression::ListLiteral(vec![]),
        ),
        "get" if lower.contains(" from the caller") => caller(rest),
        "send" if !lower.starts_with("send email ") && !lower.starts_with("send message ") => {
            send(rest)
        }
        "append" => append(rest, number, line),
        "add" if split_once_ci_outside_quotes(rest, " and save as ").is_none() => {
            return Err(CompileError::single(
                number,
                "Add requires two numbers and a result name. Use Append for a list or file",
                line,
            ));
        }
        "add" | "subtract" | "multiply" | "divide" => arithmetic(&verb.to_ascii_lowercase(), rest),
        "increase" => pair(rest, " by ").and_then(|(t, v)| {
            set(
                t,
                binary(
                    Expression::Variable(name(t)?),
                    BinaryOperator::NumericAdd,
                    parse_expression(v),
                ),
            )
        }),
        "round" => round_down(rest),
        "find" if lower.starts_with("find all matches for ") => find(
            ComprehensionKind::Filter,
            &line["Find all matches for ".len()..],
        ),
        "find" if lower.starts_with("find the first match for ") => find(
            ComprehensionKind::Find,
            &line["Find the first match for ".len()..],
        ),
        "allow" => strip_prefix_ci(rest, "the request because ").and_then(|r| decision("allow", r)),
        "deny" => strip_prefix_ci(rest, "the request because ").and_then(|r| decision("deny", r)),
        "defer" if lower.starts_with("defer to the operator's default decision") => {
            strip_prefix_ci(rest, "to the operator's default decision because ")
                .and_then(|r| decision("abstain", r))
        }
        _ => return Ok(None),
    };
    kind.map(|k| Some(statement(number, line, k)))
        .ok_or_else(|| CompileError::single(number, "Invalid procedural instruction", line))
}
