//! `#[derive(Codec)]`: the OVol v1 record codec generated from the type, so a record is defined once.
//!
//! The bytes follow the shared codec's conventions (`ovol::format::codec`, v1's, which v2 keeps for its records):
//! * fields in declaration order, each with its own `Codec`;
//! * an enum whose variants all have no fields: its discriminant as a `u8` (v1's stored tag);
//! * any other enum: the variant's position (0, 1, 2, ...) as a `u8`, then its fields.
//!
//! Attributes:
//! * `#[codec(check = path)]` on the type: `fn(&Self) -> Result<(), Error>` run after decoding;
//! * `#[codec(with = path)]` on a field: a module with `encode(&T, &mut Enc) -> Result<(), Error>` and
//!   `decode(&mut Dec) -> Result<T, Error>` for a field v1 lays out its own way;
//! * `#[codec(added)]` on a field: a field added at the end of a record after records were written without it.
//!   Always written; read as `Default` when the bytes end before it (a record written before the field existed).
//!   Only on a record's last fields (every field after an added one is added too), and only on the type a whole
//!   record decodes as, where the end of the bytes is the end of the record.
//!
//! It also derives `ovol::format::tree::Tree` (the record as a generic tree for viewers), so every stored type
//! shows field by field with no code of its own.

// No unsafe code in OVol: the compiler refuses it.
#![forbid(unsafe_code)]

use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as Tokens};
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Fields, Ident, Path, parse_macro_input};

#[proc_macro_derive(Codec, attributes(codec))]
pub fn derive_codec(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match expand(&input) {
        Ok(t) => t.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

/// The paths a `#[codec(...)]` attribute names.
#[derive(Default)]
struct Attrs {
    check: Option<Path>,
    with: Option<Path>,
    added: bool,
}

fn attrs(list: &[syn::Attribute]) -> syn::Result<Attrs> {
    let mut a = Attrs::default();
    for attr in list.iter().filter(|a| a.path().is_ident("codec")) {
        attr.parse_nested_meta(|m| {
            if m.path.is_ident("check") {
                a.check = Some(m.value()?.parse()?);
                Ok(())
            } else if m.path.is_ident("with") {
                a.with = Some(m.value()?.parse()?);
                Ok(())
            } else if m.path.is_ident("added") {
                a.added = true;
                Ok(())
            } else {
                Err(m.error("unknown codec attribute (check, with, added)"))
            }
        })?;
    }
    Ok(a)
}

fn expand(input: &DeriveInput) -> syn::Result<Tokens> {
    let name = &input.ident;
    let c = quote!(::ovol::format::codec);
    let t = quote!(::ovol::format::tree);
    let mut trees: Vec<Tokens> = Vec::new();
    let top = attrs(&input.attrs)?;
    if top.with.is_some() || top.added {
        return Err(syn::Error::new_spanned(name, "`with` and `added` go on a field"));
    }
    let (encode, decode) = match &input.data {
        Data::Struct(s) => {
            let (bind, enc, dec) = fields(&s.fields, &c)?;
            let nodes = tree_fields(&s.fields);
            trees.push(quote!(let Self #bind = self; #t::Node::Fields(vec![#(#nodes),*])));
            (quote!(let Self #bind = self; #enc), quote!(Self #dec))
        }
        Data::Enum(en) => {
            if en.variants.is_empty() {
                return Err(syn::Error::new_spanned(
                    name,
                    "an enum with no variants has nothing to store",
                ));
            }
            let unit = en.variants.iter().all(|v| matches!(v.fields, Fields::Unit));
            let mut tree_arms = Vec::new();
            let mut enc_arms = Vec::new();
            let mut dec_arms = Vec::new();
            for (i, v) in en.variants.iter().enumerate() {
                let vn = &v.ident;
                if attrs(&v.attrs)?.check.is_some() {
                    return Err(syn::Error::new_spanned(vn, "`check` goes on the type"));
                }
                let vname = vn.to_string();
                let (tbind, _, _) = fields(&v.fields, &c)?;
                let nodes = tree_fields(&v.fields);
                tree_arms.push(quote!(Self::#vn #tbind => #t::Node::Variant(#vname.to_string(), vec![#(#nodes),*]),));
                if unit {
                    // v1 stores the discriminant (BcFormat: 1, 4, 7).
                    enc_arms.push(quote!(Self::#vn => (Self::#vn as u8)));
                    dec_arms.push(quote!(t if t == Self::#vn as u8 => Self::#vn));
                } else {
                    let tag = u8::try_from(i).map_err(|_| syn::Error::new_spanned(vn, "more than 256 variants"))?;
                    let (bind, enc, dec) = fields(&v.fields, &c)?;
                    enc_arms.push(quote!(Self::#vn #bind => { #c::Codec::encode(&#tag, e)?; #enc }));
                    dec_arms.push(quote!(#tag => Self::#vn #dec));
                }
            }
            let what = name.to_string();
            let encode = if unit {
                quote!(let t: u8 = match self { #(#enc_arms,)* }; #c::Codec::encode(&t, e)?;)
            } else {
                quote!(match self { #(#enc_arms)* })
            };
            let decode = quote!(match <u8 as #c::Codec>::decode(d)? {
                #(#dec_arms,)*
                t => return Err(#c::Error(format!("{} tag {t}", #what))),
            });
            trees.push(quote!(match self { #(#tree_arms)* }));
            (encode, decode)
        }
        Data::Union(u) => return Err(syn::Error::new_spanned(u.union_token, "unions are not stored")),
    };
    let tree = &trees[0];
    let check = top.check.map(|p| quote!(#p(&v)?;));
    let (ig, tg, wc) = input.generics.split_for_impl();
    Ok(quote! {
        impl #ig #c::Codec for #name #tg #wc {
            fn encode(&self, e: &mut #c::Enc) -> ::core::result::Result<(), #c::Error> {
                #encode
                Ok(())
            }
            fn decode(d: &mut #c::Dec<'_>) -> ::core::result::Result<Self, #c::Error> {
                let v = #decode;
                #check
                Ok(v)
            }
        }
        impl #ig #t::Tree for #name #tg #wc {
            #[allow(unused_variables)]
            fn tree(&self) -> #t::Node {
                #tree
            }
        }
    })
}

/// The `Field` expressions of a struct's or a variant's fields, over the names [`fields`] binds.
fn tree_fields(f: &Fields) -> Vec<Tokens> {
    let t = quote!(::ovol::format::tree);
    f.iter()
        .enumerate()
        .map(|(i, field)| {
            let (bound, label) = match &field.ident {
                Some(id) => (id.clone(), id.to_string()),
                None => (format_ident!("f{}", i, span = Span::call_site()), i.to_string()),
            };
            let ty = &field.ty;
            quote!(#t::field(#label, ::core::any::type_name::<#ty>(), #bound))
        })
        .collect()
}

/// For a struct's or a variant's fields: the binding pattern, the encode statements (over the bound names) and
/// the constructor body that decodes them in order.
fn fields(f: &Fields, c: &Tokens) -> syn::Result<(Tokens, Tokens, Tokens)> {
    let mut names: Vec<Ident> = Vec::new();
    let mut enc = Vec::new();
    let mut dec = Vec::new();
    let mut added = false;
    for (i, field) in f.iter().enumerate() {
        let a = attrs(&field.attrs)?;
        if a.check.is_some() {
            return Err(syn::Error::new_spanned(field, "`check` goes on the type"));
        }
        if added && !a.added {
            return Err(syn::Error::new_spanned(
                field,
                "every field after an `added` one is `added` too",
            ));
        }
        added |= a.added;
        let bound = match &field.ident {
            Some(id) => id.clone(),
            None => format_ident!("f{}", i, span = Span::call_site()),
        };
        let ty = &field.ty;
        let read = match &a.with {
            Some(p) => {
                enc.push(quote!(#p::encode(#bound, e)?;));
                quote!(#p::decode(d)?)
            }
            None => {
                enc.push(quote!(#c::Codec::encode(#bound, e)?;));
                quote!(<#ty as #c::Codec>::decode(d)?)
            }
        };
        dec.push(if a.added {
            quote!(if d.at_end() { <#ty as ::core::default::Default>::default() } else { #read })
        } else {
            read
        });
        names.push(bound);
    }
    Ok(match f {
        Fields::Named(_) => (quote!({ #(#names),* }), quote!(#(#enc)*), quote!({ #(#names: #dec),* })),
        Fields::Unnamed(_) => (quote!((#(#names),*)), quote!(#(#enc)*), quote!((#(#dec),*))),
        Fields::Unit => (quote!(), quote!(), quote!()),
    })
}

/// `#[derive(Paths)]`: the record's field paths, a generic setter and getter (`ovol::models::records::paths`).
///
/// * A struct: each field is a segment (a tuple struct's by its index); `blank()` is `Default` (or an error with
///   `#[paths(no_blank)]` on the type).
/// * An enum whose variants all have no fields: a leaf named by its variants in snake case.
/// * `#[paths(skip)]` on a field leaves it out (data no layout fills, such as geometry).
#[proc_macro_derive(Paths, attributes(paths))]
pub fn derive_paths(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match expand_paths(&input) {
        Ok(t) => t.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

/// (skip, no_blank) from `#[paths(...)]`.
fn paths_attrs(list: &[syn::Attribute]) -> syn::Result<(bool, bool)> {
    let (mut skip, mut no_blank) = (false, false);
    for attr in list.iter().filter(|a| a.path().is_ident("paths")) {
        attr.parse_nested_meta(|m| {
            if m.path.is_ident("skip") {
                skip = true;
                Ok(())
            } else if m.path.is_ident("no_blank") {
                no_blank = true;
                Ok(())
            } else {
                Err(m.error("unknown paths attribute (skip, no_blank)"))
            }
        })?;
    }
    Ok((skip, no_blank))
}

fn snake(s: &str) -> String {
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                o.push('_');
            }
            o.push(c.to_ascii_lowercase());
        } else {
            o.push(c);
        }
    }
    o
}

fn expand_paths(input: &DeriveInput) -> syn::Result<Tokens> {
    let name = &input.ident;
    let p = quote!(::ovol::models::records::paths);
    let err = quote!(::ovol::format::Error);
    let value = quote!(::ovol::models::records::value::Value);
    let (_, no_blank) = paths_attrs(&input.attrs)?;
    let what = name.to_string();
    let (ig, tg, wc) = input.generics.split_for_impl();
    let body = match &input.data {
        Data::Struct(s) => {
            let mut list = Vec::new();
            let mut arms = Vec::new();
            let mut gets = Vec::new();
            let mut leaves = Vec::new();
            for (i, f) in s.fields.iter().enumerate() {
                if paths_attrs(&f.attrs)?.0 {
                    continue;
                }
                let ty = &f.ty;
                let (seg, access) = match &f.ident {
                    Some(id) => (id.to_string(), quote!(self.#id)),
                    None => {
                        let idx = syn::Index::from(i);
                        (i.to_string(), quote!(self.#idx))
                    }
                };
                list.push(quote!(<#ty as #p::Paths>::paths(&#p::join(prefix, #seg), out);));
                arms.push(quote!(#seg => #p::Paths::set(&mut #access, rest, v),));
                gets.push(quote!(#seg => #p::Paths::value(&#access, rest),));
                leaves.push(quote!(#p::Paths::leaves(&#access, &#p::join(prefix, #seg), out);));
            }
            let blank = if no_blank {
                quote!(Err(#err(format!("{} has no blank value", #what))))
            } else {
                quote!(Ok(<Self as ::core::default::Default>::default()))
            };
            quote! {
                fn paths(prefix: &str, out: &mut Vec<(String, #p::Leaf)>) {
                    #(#list)*
                }
                fn set(&mut self, path: &str, v: &#value) -> ::core::result::Result<(), #err> {
                    let (head, rest) = #p::split(path);
                    match head {
                        #(#arms)*
                        o => Err(#err(format!("{} has no field {:?}", #what, o))),
                    }
                }
                fn blank() -> ::core::result::Result<Self, #err> {
                    #blank
                }
                fn value(&self, path: &str) -> ::core::option::Option<#value> {
                    let (head, rest) = #p::split(path);
                    match head {
                        #(#gets)*
                        _ => None,
                    }
                }
                fn whole() -> bool {
                    false
                }
                fn leaves(&self, prefix: &str, out: &mut Vec<(String, #value)>) {
                    #(#leaves)*
                }
            }
        }
        Data::Enum(en) => {
            if !en.variants.iter().all(|v| matches!(v.fields, Fields::Unit)) {
                return Err(syn::Error::new_spanned(
                    name,
                    "Paths: only enums whose variants have no fields",
                ));
            }
            let names: Vec<String> = en.variants.iter().map(|v| snake(&v.ident.to_string())).collect();
            let idents: Vec<&Ident> = en.variants.iter().map(|v| &v.ident).collect();
            quote! {
                fn paths(prefix: &str, out: &mut Vec<(String, #p::Leaf)>) {
                    out.push((prefix.to_string(), #p::Leaf::Enum(&[#(#names),*])));
                }
                fn set(&mut self, path: &str, v: &#value) -> ::core::result::Result<(), #err> {
                    *self = Self::from_path(path, v)?;
                    Ok(())
                }
                fn blank() -> ::core::result::Result<Self, #err> {
                    Err(#err(format!("{} has no blank value", #what)))
                }
                fn value(&self, path: &str) -> ::core::option::Option<#value> {
                    if !path.is_empty() {
                        return None;
                    }
                    Some(#value::Text(match self { #(Self::#idents => #names,)* }.to_string()))
                }
                fn whole() -> bool {
                    true
                }
                fn leaves(&self, prefix: &str, out: &mut Vec<(String, #value)>) {
                    if let Some(v) = #p::Paths::value(self, "") {
                        out.push((prefix.to_string(), v));
                    }
                }
                fn from_path(path: &str, v: &#value) -> ::core::result::Result<Self, #err> {
                    if !path.is_empty() {
                        return Err(#err(format!("path goes past {} at {:?}", #what, path)));
                    }
                    match v {
                        #value::Text(t) => match t.as_str() {
                            #(#names => Ok(Self::#idents),)*
                            o => Err(#err(format!("{} has no value {:?}", #what, o))),
                        },
                        o => Err(#err(format!("{}: {:?} is not a name", #what, o))),
                    }
                }
            }
        }
        Data::Union(u) => return Err(syn::Error::new_spanned(u.union_token, "unions have no paths")),
    };
    Ok(quote! {
        impl #ig #p::Paths for #name #tg #wc {
            #body
        }
    })
}
