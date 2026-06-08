use diagnostic::Diagnostic;
use lexer::{Intern, TokenKind};
use span::{Span, Spanned};

use crate::{
    DECL, MODULE, Parse, ParseError,
    expr::Expr,
    item::{Item, Visibility},
};

#[derive(Debug, Clone, PartialEq)]
pub struct InlineModule {
    pub items: Vec<Spanned<Item>>,
}

impl Parse for InlineModule {
    fn is_ok(&self) -> bool {
        self.items.iter().all(|x| x.item.is_ok())
    }

    fn parse<'diag, 'source, 'index>(
        mut guard: crate::ParseGuard<'diag, 'source, 'index>,
    ) -> crate::ParseResult<Self> {
        let mut items = vec![];

        while let Ok(item) = guard.spanning(Item::parse) {
            items.push(item);
        }

        Ok(InlineModule { items })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    pub vis: Spanned<Visibility>,
    pub ident: Spanned<Intern<str>>,
    pub module: InlineModule,
}

impl Parse for Module {
    fn is_ok(&self) -> bool {
        self.vis.item.is_ok() && self.module.is_ok()
    }

    fn parse<'diag, 'source, 'index>(
        mut guard: crate::ParseGuard<'diag, 'source, 'index>,
    ) -> crate::ParseResult<Self> {
        let vis = guard.spanning(Visibility::parse)?;
        let kw = guard.next_require(TokenKind::Ident)?;
        if kw.item.symbol != *MODULE {
            return Err(ParseError::ExpectedKw(*MODULE, kw.span));
        }

        let ident = guard.next_require(TokenKind::Ident)?.map(|x| x.symbol);
        guard.next_require(TokenKind::LCurly)?;
        let module = guard.with(InlineModule::parse)?;
        guard.next_require(TokenKind::RCurly)?;

        Ok(Self { vis, ident, module })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Binding(Binding),
    ExprSemi(Expr),
    Item(Item),
}

impl Parse for Stmt {
    fn is_ok(&self) -> bool {
        match self {
            Self::Binding(v) => v.is_ok(),
            Self::ExprSemi(v) => v.is_ok(),
            Self::Item(v) => v.is_ok(),
        }
    }

    fn parse<'diag, 'source, 'index>(
        mut guard: crate::ParseGuard<'diag, 'source, 'index>,
    ) -> crate::ParseResult<Self> {
        guard.with(Item::parse).map(Self::Item).or_else(|_| {
            guard.with(Binding::parse).map(Self::Binding).or_else(|_| {
                guard
                    .with(|mut g| {
                        let expr = g.with(Expr::parse);
                        g.next_require(TokenKind::Semicolon)?;
                        Ok(expr)
                    })?
                    .map(Self::ExprSemi)
            })
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Binding {
    pub is_mutable: Option<Span>,
    pub ident: Spanned<Intern<str>>,
    pub value: Spanned<Expr>,
}

impl Parse for Binding {
    fn is_ok(&self) -> bool {
        true
    }

    fn parse<'diag, 'source, 'index>(
        mut guard: crate::ParseGuard<'diag, 'source, 'index>,
    ) -> crate::ParseResult<Self> {
        let decl = guard.next_require(TokenKind::Ident)?;
        if decl.item.symbol != *DECL {
            return Err(ParseError::ExpectedKw(*DECL, decl.span));
        }

        let is_mutable = match guard.next_require(TokenKind::Tilde) {
            Ok(v) => Some(v.span),
            Err(ParseError::TokenMismatch { .. }) => {
                let this = guard.peek().unwrap();
                if this.item.kind != TokenKind::Ident {
                    guard.diagnostics.push(Diagnostic::error(
                        this.span,
                        format!("expected `~` or Ident, got {:?}", this.item.kind),
                        None,
                    ));
                }

                None
            }
            Err(e) => return Err(e),
        };

        let ident = guard.next_require(TokenKind::Ident)?.map(|x| x.symbol);

        guard.next_require(TokenKind::Equal)?;

        let value = guard.spanning(Expr::parse)?;
        guard.next_require(TokenKind::Semicolon)?;

        Ok(Self {
            is_mutable,
            ident,
            value,
        })
    }
}

#[cfg(test)]
mod tests {
    use lexer::Intern;
    use span::{Span, Spanned};

    use crate::{
        assert_eq,
        expr::{
            BaseExpr, Expr,
            literal::{IntegerLiteral, Literal},
        },
        stmt::{Binding, Stmt},
    };

    #[test]
    fn parse_binding() {
        assert_eq(
            "decl x = 5;",
            Spanned::new(
                Span::new(0, 11),
                Stmt::Binding(Binding {
                    is_mutable: None,
                    ident: Spanned::new(Span::new(5, 6), Intern::from("x")),
                    value: Spanned::new(
                        Span::new(9, 10),
                        Expr::Base(BaseExpr::Literal(Literal::Int(IntegerLiteral::Ok(5)))),
                    ),
                }),
            ),
        );
    }

    #[test]
    fn parse_mut_binding() {
        assert_eq(
            "decl ~x = 5;",
            Spanned::new(
                Span::new(0, 12),
                Stmt::Binding(Binding {
                    is_mutable: Some(Span::new(5, 6)),
                    ident: Spanned::new(Span::new(6, 7), Intern::from("x")),
                    value: Spanned::new(
                        Span::new(10, 11),
                        Expr::Base(BaseExpr::Literal(Literal::Int(IntegerLiteral::Ok(5)))),
                    ),
                }),
            ),
        )
    }
}
