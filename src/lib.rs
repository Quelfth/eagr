use std::vec;

use proc_macro::{Delimiter, Group, Ident, Punct, Spacing, Span, TokenStream, TokenTree};

fn kw(kw: &str) -> TokenTree {
    TokenTree::Ident(Ident::new(kw, Span::call_site()))
}

fn punct(punct: char) -> TokenTree {
    TokenTree::Punct(Punct::new(punct, Spacing::Alone))
}

fn tuple(items: impl IntoIterator<Item = TokenTree>) -> TokenTree {
    TokenTree::Group(Group::new(
        Delimiter::Parenthesis,
        items
            .into_iter()
            .flat_map(|value| [value, punct(',')])
            .collect(),
    ))
}

#[proc_macro]
pub fn eagr(tokens: TokenStream) -> TokenStream {
    fn process(
        tokens: TokenStream,
        names: &mut Vec<TokenTree>,
        values: &mut Vec<TokenTree>,
    ) -> vec::IntoIter<TokenTree> {
        let mut result = Vec::new();

        enum Sigil {
            Dollar(TokenTree),
            E(TokenTree),
            EBang(TokenTree, TokenTree),
            Eagr(TokenTree),
            EagrBang(TokenTree, TokenTree),
        }

        impl Sigil {
            fn is_hoist(&self) -> bool {
                use Sigil::*;
                matches!(self, Dollar(_) | EBang(..))
            }

            fn push_to(self, vec: &mut Vec<TokenTree>) {
                use Sigil::*;
                match self {
                    Dollar(tt) | E(tt) | Eagr(tt) => vec.push(tt),
                    EBang(name, bang) | EagrBang(name, bang) => {
                        vec.push(name);
                        vec.push(bang);
                    }
                }
            }
        }

        let mut sigil = None;

        for token in tokens {
            match &token {
                TokenTree::Ident(ident) if sigil.is_none() && ident.to_string() == "E" => {
                    sigil = Some(Sigil::E(token));
                }
                TokenTree::Ident(ident) if sigil.is_none() && ident.to_string() == "eagr" => {
                    sigil = Some(Sigil::Eagr(token));
                }
                TokenTree::Punct(punct)
                    if sigil.is_none() && matches!(punct.as_char(), '$' | '#') =>
                {
                    sigil = Some(Sigil::Dollar(token))
                }
                TokenTree::Punct(punct)
                    if sigil
                        .as_ref()
                        .is_some_and(|s| matches!(s, Sigil::E(_) | Sigil::Eagr(_)))
                        && matches!(punct.as_char(), '!') =>
                {
                    match sigil.unwrap() {
                        Sigil::E(name) => sigil = Some(Sigil::EBang(name, token)),
                        Sigil::Eagr(name) => sigil = Some(Sigil::EagrBang(name, token)),
                        _ => unreachable!(),
                    }
                }
                TokenTree::Group(group)
                    if sigil.as_ref().is_some_and(|s| s.is_hoist())
                        && group.delimiter() == Delimiter::Brace =>
                {
                    sigil = None;
                    let decl_name = TokenTree::Ident(Ident::new(
                        &format!("capture{}", names.len()),
                        Span::mixed_site(),
                    ));
                    names.push(decl_name.clone());
                    values.push(token);

                    result.push(decl_name);
                }
                _ => {
                    let mut token = token;
                    if let Some(sigil) = sigil.take() {
                        if matches!(sigil, Sigil::EagrBang(..))
                            && let TokenTree::Group(group) = &token
                        {
                            token = Group::new(group.delimiter(), eagr(group.stream())).into();
                        } else {
                            sigil.push_to(&mut result);
                        }
                    }
                    if let TokenTree::Group(group) = token {
                        result.push(
                            Group::new(
                                group.delimiter(),
                                process(group.stream(), names, values).collect(),
                            )
                            .into(),
                        );
                    } else {
                        result.push(token);
                    }
                }
            }
        }

        result.into_iter()
    }

    let mut names = Vec::new();
    let mut values = Vec::new();
    let body = process(tokens, &mut names, &mut values);

    let tokens = [
        kw("let"),
        tuple(names),
        punct('='),
        tuple(values),
        punct(';'),
    ];

    TokenTree::Group(Group::new(
        Delimiter::Brace,
        tokens.into_iter().chain(body).collect(),
    ))
    .into()
}
