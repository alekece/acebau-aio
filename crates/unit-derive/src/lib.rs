//! Derives `acebau_unit::Unit` for the units of a dimension.
//!
//! On an enum, each variant is a unit `#[unit(symbol = "...", factor = N)]`, where the factor is how many of the
//! smallest unit make one of it. The smallest unit is marked `#[default]` and has the factor 1, so converting to it
//! only multiplies. The derive also adds a `from_<unit>s` constructor per unit to the dimension's `Metric`, through
//! an extension trait named after the dimension, such as `EnergyMetric` for `EnergyUnit`, with the enum's visibility.
//!
//! On a unit struct, the dimension has a single unit, written with the optional `#[unit(symbol = "...")]`.

use darling::{
    Error, FromDeriveInput, FromVariant,
    ast::{Data, Style},
    util::Ignored,
};
use heck::ToSnakeCase;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Attribute, DeriveInput, Ident, Visibility, parse_macro_input};

/// A type deriving `Unit`.
#[derive(FromDeriveInput)]
#[darling(attributes(unit), supports(enum_unit, struct_unit))]
struct UnitInput {
    ident: Ident,
    vis: Visibility,
    data: Data<UnitVariant, Ignored>,
    #[darling(default)]
    symbol: String,
}

/// A unit of an enum deriving `Unit`.
#[derive(FromVariant)]
#[darling(attributes(unit), forward_attrs(default))]
struct UnitVariant {
    ident: Ident,
    attrs: Vec<Attribute>,
    symbol: String,
    factor: u64,
}

impl UnitInput {
    /// The dimension's name: the type's name without its `Unit` suffix.
    fn name(&self) -> String {
        let ident = self.ident.to_string();

        ident.strip_suffix("Unit").unwrap_or(&ident).to_owned()
    }

    fn expand(&self) -> Result<TokenStream, Error> {
        match &self.data {
            Data::Enum(variants) => self.expand_enum(variants),
            Data::Struct(fields) if fields.style == Style::Unit => Ok(self.expand_struct()),
            Data::Struct(_) => Err(Error::unsupported_shape("struct with fields").with_span(&self.ident)),
        }
    }

    fn expand_struct(&self) -> TokenStream {
        let ident = &self.ident;
        let name = self.name();
        let symbol = &self.symbol;

        quote! {
            impl ::acebau_unit::Unit for #ident {
                const NAME: &'static str = #name;

                fn factor(self) -> ::acebau_unit::Decimal {
                    ::acebau_unit::Decimal::ONE
                }

                fn largest() -> Self {
                    Self
                }
            }

            impl ::core::fmt::Display for #ident {
                fn fmt(&self, formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                    formatter.write_str(#symbol)
                }
            }
        }
    }

    fn expand_enum(&self, variants: &[UnitVariant]) -> Result<TokenStream, Error> {
        Self::check_factors(&self.ident, variants)?;

        let ident = &self.ident;
        let vis = &self.vis;
        let name = self.name();
        let extension = format_ident!("{name}Metric");
        let extension_doc = format!("The constructors of a quantity of {name}, one per unit.");
        let idents: Vec<_> = variants.iter().map(|variant| &variant.ident).collect();
        let symbols = variants.iter().map(|variant| &variant.symbol);
        let factors = variants.iter().map(|variant| variant.factor);
        let constructors: Vec<_> = variants
            .iter()
            .map(|variant| format_ident!("from_{}s", variant.ident.to_string().to_snake_case()))
            .collect();
        let docs = variants
            .iter()
            .map(|variant| format!("A quantity of `value` {}.", variant.symbol));
        let largest = variants
            .iter()
            .max_by_key(|variant| variant.factor)
            .map(|variant| &variant.ident);

        Ok(quote! {
            impl ::acebau_unit::Unit for #ident {
                const NAME: &'static str = #name;

                fn factor(self) -> ::acebau_unit::Decimal {
                    match self {
                        #(Self::#idents => ::acebau_unit::Decimal::from(#factors),)*
                    }
                }

                fn largest() -> Self {
                    Self::#largest
                }
            }

            impl ::core::fmt::Display for #ident {
                fn fmt(&self, formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                    formatter.write_str(match self {
                        #(Self::#idents => #symbols,)*
                    })
                }
            }

            #[doc = #extension_doc]
            #vis trait #extension {
                #(
                    #[doc = #docs]
                    fn #constructors(value: impl ::core::convert::Into<::acebau_unit::Decimal>) -> Self;
                )*
            }

            impl #extension for ::acebau_unit::Metric<#ident> {
                #(
                    fn #constructors(value: impl ::core::convert::Into<::acebau_unit::Decimal>) -> Self {
                        Self::with_unit(value, #ident::#idents)
                    }
                )*
            }
        })
    }

    /// Checks that the `#[default]` unit is the smallest, with the factor 1, and that no two units are equal.
    fn check_factors(ident: &Ident, variants: &[UnitVariant]) -> Result<(), Error> {
        let mut errors = Error::accumulator();
        let defaults: Vec<_> = variants
            .iter()
            .filter(|variant| variant.attrs.iter().any(|attr| attr.path().is_ident("default")))
            .collect();

        match defaults.as_slice() {
            [smallest] if smallest.factor != 1 => {
                errors.push(
                    Error::custom("the `#[default]` unit is the smallest: its factor is 1").with_span(&smallest.ident),
                );
            }
            [_] => {}
            _ => errors.push(Error::custom("mark the smallest unit, and only it, with `#[default]`").with_span(ident)),
        }

        for (index, variant) in variants.iter().enumerate() {
            if variant.factor == 0 {
                errors.push(Error::custom("a unit's factor is at least 1").with_span(&variant.ident));
            }

            if variants[..index].iter().any(|other| other.factor == variant.factor) {
                errors.push(Error::custom("another unit has the same factor").with_span(&variant.ident));
            }
        }

        errors.finish()
    }
}

#[proc_macro_derive(Unit, attributes(unit))]
pub fn derive_unit(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    UnitInput::from_derive_input(&input)
        .and_then(|unit| unit.expand())
        .unwrap_or_else(Error::write_errors)
        .into()
}
