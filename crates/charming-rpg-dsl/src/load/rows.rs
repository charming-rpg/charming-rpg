//! The rows a `for_each` goes over when it keeps only some of a table's,
//! `for_each = filter(table.x, each.KIND == "rope")`. The blocks are made as
//! the game loads, so its condition is worked out then, from the row's own
//! cells and what is written in it, and nothing else (see Making blocks from
//! a table in docs/dsl/tables.md).

use crate::decimal::Decimal;
use crate::diag::{Diagnostic, closest};
use crate::expr::{BinaryOp, Expr, ExprKind, UnaryOp};

/// A row's cells, by column, with its key as `key`.
type Cells = [(String, Expr)];

/// Those of `rows` whose cells `cond` holds for, in order, or why it cannot
/// be worked out.
pub(super) fn kept<R>(
    cond: &Expr,
    rows: Vec<R>,
    cells: impl Fn(&R) -> &Cells,
    table: &str,
    columns: &[&str],
) -> Result<Vec<R>, Diagnostic> {
    let mut out = Vec::new();
    for row in rows {
        let of = Row {
            cells: cells(&row),
            table,
            columns,
        };
        if of.holds(cond)? {
            out.push(row);
        }
    }
    Ok(out)
}

struct Row<'a> {
    cells: &'a Cells,
    table: &'a str,
    columns: &'a [&'a str],
}

impl Row<'_> {
    fn holds(&self, e: &Expr) -> Result<bool, Diagnostic> {
        match self.value(e)?.kind {
            ExprKind::Bool(b) => Ok(b),
            _ => Err(Diagnostic::new(
                e.span,
                "the condition of a `for_each` must be true or false for every row",
            )
            .with_help("e.g. `for_each = filter(table.items, each.KIND == \"rope\")`")),
        }
    }

    /// What `e` comes to for this row: a cell, or something written out.
    fn value(&self, e: &Expr) -> Result<Expr, Diagnostic> {
        let truth = |b: bool| Expr::new(ExprKind::Bool(b), e.span);
        Ok(match &e.kind {
            ExprKind::Null | ExprKind::Bool(_) | ExprKind::Number(_) | ExprKind::String(_) => {
                e.clone()
            }
            ExprKind::Array(items) => Expr::new(
                ExprKind::Array(
                    items
                        .iter()
                        .map(|i| self.value(i))
                        .collect::<Result<_, _>>()?,
                ),
                e.span,
            ),
            ExprKind::GetAttr(of, column) if matches!(&of.kind, ExprKind::Var(v) if v == "each") => {
                self.cell(e, column)?
            }
            // A block by its name, as a cell names one, e.g. `definition.x`
            ExprKind::GetAttr(of, _) if matches!(&of.kind, ExprKind::Var(v) if super::Kind::from_prefix(v).is_some()) => {
                e.clone()
            }
            ExprKind::Unary(UnaryOp::Not, of) => truth(!self.holds(of)?),
            ExprKind::Unary(UnaryOp::Neg, _) if e.number().is_some() => e.clone(),
            ExprKind::Binary(BinaryOp::And, a, b) => truth(self.holds(a)? && self.holds(b)?),
            ExprKind::Binary(BinaryOp::Or, a, b) => truth(self.holds(a)? || self.holds(b)?),
            ExprKind::Binary(BinaryOp::Eq, a, b) => truth(same(&self.value(a)?, &self.value(b)?)),
            ExprKind::Binary(BinaryOp::NotEq, a, b) => {
                truth(!same(&self.value(a)?, &self.value(b)?))
            }
            ExprKind::Binary(
                op @ (BinaryOp::Less | BinaryOp::LessEq | BinaryOp::Greater | BinaryOp::GreaterEq),
                a,
                b,
            ) => {
                let (a, b) = (self.number(a)?, self.number(b)?);
                truth(match op {
                    BinaryOp::Less => a < b,
                    BinaryOp::LessEq => a <= b,
                    BinaryOp::Greater => a > b,
                    _ => a >= b,
                })
            }
            ExprKind::Call(f, args) if f == "contains" && args.len() == 2 => {
                let item = self.value(&args[1])?;
                match self.value(&args[0])?.kind {
                    ExprKind::Array(items) => truth(items.iter().any(|i| same(i, &item))),
                    _ => {
                        return Err(Diagnostic::new(
                            args[0].span,
                            "`contains` looks in a list, and this is not one",
                        ));
                    }
                }
            }
            _ => {
                return Err(Diagnostic::new(
                    e.span,
                    "the condition of a `for_each` is worked out as the game loads, so it reads only the row's own cells",
                )
                .with_help("compare `each.<column>` or `each.key` with what is written here, e.g. `each.KIND == \"rope\"`, with `<`, `&&`, `||`, `!` and `contains(list, item)`; what is only known in play goes in the block's `when`"));
            }
        })
    }

    fn number(&self, e: &Expr) -> Result<Decimal, Diagnostic> {
        self.value(e)?.number().ok_or_else(|| {
            Diagnostic::new(e.span, "only numbers are in order, and this is not one")
        })
    }

    fn cell(&self, e: &Expr, column: &str) -> Result<Expr, Diagnostic> {
        if let Some((_, value)) = self.cells.iter().find(|(n, _)| n == column) {
            return Ok(value.clone());
        }
        let d = Diagnostic::new(
            e.span,
            format!("table `{}` has no column `{column}`", self.table),
        );
        Err(match closest(column, self.columns.iter().copied()) {
            Some(c) => d.with_help(format!("did you mean `{c}`?")),
            None => d,
        })
    }
}

/// Whether two cells say the same, wherever each was written.
fn same(a: &Expr, b: &Expr) -> bool {
    match (&a.kind, &b.kind) {
        (ExprKind::Array(x), ExprKind::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b))
        }
        (ExprKind::GetAttr(..), ExprKind::GetAttr(..)) => {
            a.path().is_some() && a.path() == b.path()
        }
        (ExprKind::GetAttr(..), _) | (_, ExprKind::GetAttr(..)) => false,
        _ => match (a.number(), b.number()) {
            (Some(x), Some(y)) => x == y,
            _ => a.kind == b.kind,
        },
    }
}
