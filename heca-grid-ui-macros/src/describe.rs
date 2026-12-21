//! Code emitted into the extension crate. No dependency from grid-ui to the host.
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields, Type};

pub(super) fn live_type(ty: &Type) -> Option<&Type> {
    let Type::Path(path) = ty else { return None };
    let segment = path.path.segments.last()?;
    if segment.ident == "LiveValue"
        && let syn::PathArguments::AngleBracketed(args) = &segment.arguments
        && let Some(syn::GenericArgument::Type(inner)) = args.args.first()
    {
        Some(inner)
    } else {
        None
    }
}

pub(super) fn expand(input: DeriveInput) -> syn::Result<TokenStream> {
    let Data::Struct(ref data) = input.data else {
        return Err(syn::Error::new_spanned(
            input,
            "Describe needs a view struct",
        ));
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(syn::Error::new_spanned(
            &data.fields,
            "expected named view properties",
        ));
    };
    let name = &input.ident;
    let vis = &input.vis;
    let (generics, args, clause) = input.generics.split_for_impl();
    let mut names = Vec::new();
    let mut types = Vec::new();
    let mut params = Vec::new();
    let mut reads = Vec::new();
    let mut values = Vec::new();
    for (index, field) in fields.named.iter().enumerate() {
        let ident = field.ident.as_ref().expect("named field");
        let inner = live_type(&field.ty).ok_or_else(|| {
            syn::Error::new_spanned(&field.ty, "a described property must be LiveValue<T>")
        })?;
        let key = syn::ext::IdentExt::unraw(ident).to_string();
        let position = syn::Index::from(index);
        let optional = field
            .attrs
            .iter()
            .any(|attr| attr.path().is_ident("optional"));
        names.push(key.clone());
        types.push(inner);
        params.push(quote::format_ident!("P{index}"));
        reads.push(if optional {
            quote!(reader.optional::<#inner>(#key))
        } else {
            quote!(reader.required::<#inner>(#key)?)
        });
        values.push(quote!(#ident: source.clone().map(|data| data.#position.clone())));
    }
    Ok(quote! {
        impl #generics #name #args #clause {
            /// Register this view with a host under its wire identifier.
            #vis fn definition(id: &str) -> ::heca::WidgetDefinition {
                #[derive(PartialEq)]
                struct __HecaValues<#(#params),*>(#(#params),*);
                ::heca::WidgetDefinition::__view::<__HecaValues<#(#types),*>, Self>(
                    id, stringify!(#name), &[#(#names),*],
                    |reader| ::core::result::Result::Ok(__HecaValues(#(#reads,)*)),
                    |source| Self { #(#values,)* },
                )
            }
        }
    })
}
