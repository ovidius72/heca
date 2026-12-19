//! Resolve the hooks on their concrete owner, before the tree holds it as a component.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{FnArg, Generics, ImplItem, ItemImpl, Type};

pub(super) fn definition(
    generics: &Generics,
    ty: impl quote::ToTokens,
    fields: TokenStream,
) -> TokenStream {
    let (params, _, bounds) = generics.split_for_impl();
    quote! {
        impl #params ::heca_grid_ui::component::intrinsic::Definition for #ty #bounds {
            #fields
            fn intrinsic_hooks(&self) -> ::heca_grid_ui::component::intrinsic::Declaration<'_> {
                // Used only when the owner has no inherent lifecycle declaration.
                #[allow(unused_imports)]
                use ::heca_grid_ui::component::intrinsic::WithoutHooks as _;
                self.__heca_declared_lifecycle()
            }
        }
    }
}

pub(super) fn bridge(mut item: ItemImpl, provider: bool) -> syn::Result<TokenStream> {
    let target = if provider { "Provider" } else { "Component" };
    if !item
        .trait_
        .as_ref()
        .is_some_and(|(_, p, _)| p.segments.last().is_some_and(|s| s.ident == target))
    {
        return Err(syn::Error::new_spanned(
            item,
            format!("this attribute belongs on an impl {target}"),
        ));
    }
    let ty = &item.self_ty;
    let (params, _, bounds) = item.generics.split_for_impl();
    let def = definition(&item.generics, ty, TokenStream::new());
    item.items.push(syn::parse_quote! {
        fn intrinsic_hooks(&self) -> ::heca_grid_ui::component::intrinsic::Declaration<'_> {
            ::heca_grid_ui::component::intrinsic::Definition::intrinsic_hooks(self)
        }
    });
    let drop_impl = (!provider).then(|| {
        quote! {
            const _: () = {
                mod witness {
                    pub struct Dropping(());
                    pub(super) const IN_DROP: Dropping = Dropping(());
                }
                impl #params ::heca_grid_ui::component::intrinsic::WidgetDrop for #ty #bounds {
                    type Witness = witness::Dropping;
                }
                impl #params ::core::ops::Drop for #ty #bounds {
                    fn drop(&mut self) {
                        ::heca_grid_ui::component::intrinsic::dropping(self, witness::IN_DROP);
                    }
                }
            };
        }
    });
    Ok(quote! { #item #def #drop_impl })
}

pub(super) fn hooks(item: ItemImpl) -> syn::Result<TokenStream> {
    if item.trait_.is_some() || item.items.is_empty() {
        return Err(syn::Error::new_spanned(
            item,
            "declare lifecycle methods in an inherent impl",
        ));
    }
    let path = quote!(::heca_grid_ui::component::intrinsic);
    let mut mount = Vec::new();
    let mut interests = Vec::new();
    let mut appear = Vec::new();
    let mut disappear = Vec::new();
    let mut unmount = Vec::new();
    let (params, args, bounds) = item.generics.split_for_impl();
    let mut signatures = Vec::new();
    let mut implementations = Vec::new();
    for member in &item.items {
        let ImplItem::Fn(method) = member else {
            return Err(syn::Error::new_spanned(
                member,
                "expected a lifecycle method",
            ));
        };
        if !matches!(method.vis, syn::Visibility::Inherited) {
            return Err(syn::Error::new_spanned(
                &method.vis,
                "a lifecycle hook is private to the runtime; omit its visibility",
            ));
        }
        let sig = &method.sig;
        let name = &sig.ident;
        let mounting = name == "on_mount";
        if !matches!(
            name.to_string().as_str(),
            "on_mount" | "on_unmount" | "on_appear" | "on_disappear"
        ) {
            return Err(syn::Error::new_spanned(
                name,
                "expected on_mount, on_appear, on_disappear or on_unmount",
            ));
        }
        if !sig.receiver().is_some_and(|r| {
            r.reference.is_some() && r.mutability.is_none() && r.colon_token.is_none()
        }) || sig.inputs.len() > if mounting { 2 } else { 1 }
            || sig.asyncness.is_some()
            || sig.unsafety.is_some()
            || sig.abi.is_some()
            || sig.constness.is_some()
            || sig.variadic.is_some()
            || !sig.generics.params.is_empty()
            || sig.generics.where_clause.is_some()
        {
            return Err(syn::Error::new_spanned(
                sig,
                "use fn hook(&self); only on_mount may also borrow the window context and return an owned resource",
            ));
        }
        let cfg: Vec<_> = method
            .attrs
            .iter()
            .filter(|a| a.path().is_ident("cfg") || a.path().is_ident("cfg_attr"))
            .collect();
        let internal = quote::format_ident!("__heca_{name}");
        let mut implementation = method.clone();
        implementation.sig.ident = internal.clone();
        let signature = &implementation.sig;
        signatures.push(quote!(#(#cfg)* #signature;));
        implementations.push(implementation);
        let hook = quote!(<Self as DeclaredHooks #args>::#internal);
        let call = match sig.inputs.iter().nth(1) {
            Some(FnArg::Typed(arg)) if matches!(arg.ty.as_ref(), Type::Reference(r) if r.mutability.is_none()) =>
            {
                quote!(__mount.run_mount_context(__owner, __context, |cx| #hook(__owner, cx)))
            }
            Some(arg) => {
                return Err(syn::Error::new_spanned(
                    arg,
                    "the mount context is borrowed as &MountCx",
                ));
            }
            None if mounting => quote!(__mount.run_mount(|| #hook(__owner))),
            None => quote!(#hook(__owner)),
        };
        if mounting {
            mount.push(quote!(#(#cfg)* { #call; }));
        } else {
            let watches = name != "on_unmount";
            let ends = !watches;
            interests.push(quote!(#(#cfg)* { __mount.declare(#watches, #ends); }));
            let phase = match name.to_string().as_str() {
                "on_appear" => &mut appear,
                "on_disappear" => &mut disappear,
                _ => &mut unmount,
            };
            phase.push(quote!(#(#cfg)* { let (): () = #call; }));
        }
    }
    let ty = &item.self_ty;
    let attributes = &item.attrs;
    Ok(quote! {
        #(#attributes)*
        const _: () = {
            // The trait has no path outside this scope, even in the component's defining module.
            trait DeclaredHooks #params #bounds { #(#signatures)* }
            impl #params DeclaredHooks #args for #ty #bounds { #(#implementations)* }
            impl #params #ty #bounds {
                #[doc(hidden)]
                pub(crate) fn __heca_declared_lifecycle(&self) -> #path::Declaration<'_> {
                    fn declared<T: #path::Definition>(_: &T) {}
                    declared(self);
                    #path::Declaration::bind(self, |erased, phase| {
                        let __owner = erased.downcast_ref::<Self>().expect("lifecycle declaration bound to its own type");
                        match phase {
                            #path::PhaseKind::Mount(__mount, __context) => {
                                #(#interests)*
                                #(#mount)*
                            }
                            #path::PhaseKind::Appear => { #(#appear)* }
                            #path::PhaseKind::Disappear => { #(#disappear)* }
                            #path::PhaseKind::Unmount => { #(#unmount)* }
                        }
                    })
                }
            }
        };
    })
}
