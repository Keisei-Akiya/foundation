use std::{fs, path::Path};

use syn::{spanned::Spanned, visit::Visit, Expr, ExprLit, ExprRange, Lit};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Violation {
    line: usize,
    value: String,
}

fn is_status_line(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() >= 5
        && bytes[..3].iter().all(u8::is_ascii_digit)
        && bytes[3] == b' '
        && bytes[4].is_ascii_uppercase()
}

fn integer(expr: &Expr) -> Option<u64> {
    match expr {
        Expr::Lit(ExprLit {
            lit: Lit::Int(value),
            ..
        }) => value.base10_parse().ok(),
        _ => None,
    }
}

struct StatusVisitor {
    violations: Vec<Violation>,
}

impl<'ast> Visit<'ast> for StatusVisitor {
    fn visit_expr_lit(&mut self, expression: &'ast ExprLit) {
        if let Lit::Str(value) = &expression.lit {
            let value = value.value();
            if is_status_line(&value) {
                self.violations.push(Violation {
                    line: expression.span().start().line,
                    value,
                });
            }
        }
        syn::visit::visit_expr_lit(self, expression);
    }

    fn visit_expr_range(&mut self, expression: &'ast ExprRange) {
        if let (Some(start), Some(end)) = (&expression.start, &expression.end) {
            if let (Some(start), Some(end)) = (integer(start), integer(end)) {
                if (100..=599).contains(&start) && (101..=600).contains(&end) && start < end {
                    self.violations.push(Violation {
                        line: expression.span().start().line,
                        value: format!("{start}..{end}"),
                    });
                }
            }
        }
        syn::visit::visit_expr_range(self, expression);
    }
}

fn find_violations(source: &str) -> Vec<Violation> {
    let syntax = syn::parse_file(source).expect("source file must parse");
    let mut visitor = StatusVisitor {
        violations: Vec::new(),
    };
    visitor.visit_file(&syntax);
    visitor.violations
}

fn rust_files(directory: &Path) -> Vec<std::path::PathBuf> {
    fs::read_dir(directory)
        .expect("source directory must be readable")
        .map(|entry| entry.expect("directory entry must be readable").path())
        .flat_map(|path| {
            if path.is_dir() {
                rust_files(&path)
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                vec![path]
            } else {
                Vec::new()
            }
        })
        .collect()
}

#[test]
fn source_has_no_hardcoded_http_status() {
    let violations: Vec<_> = rust_files(Path::new("src"))
        .into_iter()
        .flat_map(|path| {
            let source = fs::read_to_string(&path).expect("Rust source must be readable");
            find_violations(&source).into_iter().map(move |violation| {
                format!("{}:{}: {}", path.display(), violation.line, violation.value)
            })
        })
        .collect();
    assert!(
        violations.is_empty(),
        "hardcoded HTTP statuses found:\n{}",
        violations.join("\n")
    );
}

#[cfg(test)]
mod tests {
    use super::find_violations;
    use proptest::prelude::*;

    #[test]
    fn detects_status_string_and_range_but_ignores_comments() {
        let source = "// \"400 Bad Request\"\nconst A: &str = \"400 Bad Request\";\nfn f() { let _ = (200..300).contains(&202); }";
        let found = find_violations(source);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].line, 2);
        assert_eq!(found[1].line, 3);
    }

    #[test]
    fn status_code_constant_is_allowed() {
        assert!(find_violations("fn f() { let status = StatusCode::BAD_REQUEST; }").is_empty());
    }

    proptest! {
        #[test]
        fn detects_status_string_variants(code in 100u16..600, suffix in prop::sample::select(vec!["OK", "ERROR", "CUSTOM"])) {
            let source = format!("const STATUS: &str = \"{code} {suffix}\";");
            prop_assert_eq!(find_violations(&source).len(), 1);
        }

        #[test]
        fn detects_http_like_numeric_ranges(hundred in 1u16..6) {
            let start = hundred * 100;
            let end = start + 100;
            let source = format!("fn f() {{ let _ = {start}..{end}; }}");
            prop_assert_eq!(find_violations(&source).len(), 1);
        }
    }
}
