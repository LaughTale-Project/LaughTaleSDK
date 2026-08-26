use proc_macro::TokenStream;
use quote::quote;
use syn::{ItemStruct, LitStr, Token, parse::Parse, parse_macro_input};

struct NightlyArgs {
    feature: LitStr,
}

impl Parse for NightlyArgs {
    fn parse(input: syn::parse::ParseStream<'_>) -> syn::Result<Self> {
        let name: syn::Ident = input.parse()?;
        if name != "feature" {
            return Err(syn::Error::new(name.span(), "expected feature"));
        }
        input.parse::<Token![=]>()?;
        let feature = input.parse::<LitStr>()?;
        if !input.is_empty() {
            return Err(input.error("unexpected nightly attribute arguments"));
        }
        Ok(Self { feature })
    }
}

#[proc_macro_attribute]
pub fn nightly(args: TokenStream, item: TokenStream) -> TokenStream {
    let args = parse_macro_input!(args as NightlyArgs);
    let item = parse_macro_input!(item as ItemStruct);
    let feature = args.feature.value();
    if !valid_feature_name(&feature) {
        return syn::Error::new(
            args.feature.span(),
            "nightly feature must be a non-empty ASCII snake_case identifier",
        )
        .into_compile_error()
        .into();
    }
    let ident = &item.ident;
    quote! {
        #item

        impl crate::nightly::NightlyContract for #ident {
            const NIGHTLY_FEATURE: &'static str = #feature;
        }

        inventory::submit! {
            crate::nightly::NightlyFeatureRegistration { name: #feature }
        }
    }
    .into()
}

fn valid_feature_name(feature: &str) -> bool {
    let mut characters = feature.chars();
    matches!(characters.next(), Some('a'..='z'))
        && characters.all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
        })
}
