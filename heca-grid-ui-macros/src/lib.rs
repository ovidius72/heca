//! Derives the declarative property surface **from the widgets' own builder methods**.
//!
//! The defect this exists to remove: `realize` (app-side) used to hand-write a reader for every
//! property of every widget. Nothing forced that list to keep up with the library, so capabilities
//! that widgets genuinely had — an `Input`'s placeholder, a `ScrollRegion`'s second axis — were
//! simply unreachable from a description. Silently: no warning, no log, no failing test.
//!
//! So the property list is no longer written anywhere. A builder marked [`macro@prop`] *is* the
//! declarative surface, and [`macro@props`] generates the translation from it.
//!
//! ```ignore
//! #[props]
//! impl Input {
//!     #[prop] pub fn placeholder(mut self, s: impl Into<String>) -> Self { .. }
//!     #[prop] pub fn value(mut self, s: impl Into<String>) -> Self { .. }
//!     pub fn on_change(self, f: impl Fn(Action)) -> Self { .. }   // unmarked ⇒ host-only
//! }
//! ```
//!
//! **`heca-grid-ui` never learns what a plugin is.** The generated code speaks only `PropInput`,
//! a neutral scalar owned by the library; the app converts its own model into that at the boundary.
//! The crate graph (`heca` → `heca-grid-ui`, never the reverse) is untouched.

use proc_macro::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, Fields, ImplItem, ItemImpl, Type, parse_macro_input};

mod describe;
mod lifecycle_codegen;

/// Generate a registerable definition from the live properties of a Heca view.
#[proc_macro_derive(Describe)]
pub fn describe(item: TokenStream) -> TokenStream {
    describe::expand(parse_macro_input!(item as DeriveInput))
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Declare the concrete owner of a native widget's intrinsic hooks, on its `impl Component`.
#[proc_macro_attribute]
pub fn widget(attr: TokenStream, item: TokenStream) -> TokenStream {
    if !attr.is_empty() {
        return syn::Error::new(
            proc_macro2::Span::call_site(),
            "#[widget] takes no arguments",
        )
        .to_compile_error()
        .into();
    }
    lifecycle_codegen::bridge(parse_macro_input!(item as ItemImpl), false)
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}

/// Bridge a dock controller's intrinsic declaration before placement erases its concrete type.
#[proc_macro_attribute]
pub fn provider(attr: TokenStream, item: TokenStream) -> TokenStream {
    if !attr.is_empty() {
        return syn::Error::new(
            proc_macro2::Span::call_site(),
            "#[provider] takes no arguments",
        )
        .to_compile_error()
        .into();
    }
    lifecycle_codegen::bridge(parse_macro_input!(item as ItemImpl), true)
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}

/// Declare only the lifetime methods this native widget or view needs, on its inherent `impl`.
#[proc_macro_attribute]
pub fn lifecycle(attr: TokenStream, item: TokenStream) -> TokenStream {
    if !attr.is_empty() {
        return syn::Error::new(
            proc_macro2::Span::call_site(),
            "#[lifecycle] takes no hook list",
        )
        .to_compile_error()
        .into();
    }
    lifecycle_codegen::hooks(parse_macro_input!(item as ItemImpl))
        .unwrap_or_else(|e| e.to_compile_error())
        .into()
}

/// Generate `SetProp` for an `impl` block from the builders inside it marked `#[prop]`.
///
/// Emits `set_prop(self, key, value) -> Self` — **by value**, because that is the shape every
/// builder in this library already has (`fn gap(mut self, v: f32) -> Self`). A `&mut self` setter
/// could not call them without `Default` on every widget.
///
/// Also emits `PROP_NAMES` (what this widget exposes) and `HOST_ONLY_BUILDERS` (what it
/// deliberately does not), which is what the drift guard compares against the real method list.
///
/// **Properties are order-independent, and nobody has to think about that.** They are applied
/// after children are attached, so a builder that reads its children sees the real ones. There is no early/late marker and no sequencing for an
/// author, a caller or an agent to reason about. If a widget ever *does* have two properties whose
/// order matters, that is a bug in the widget — fix it there, do not push the ordering onto
/// everyone else.
#[proc_macro_attribute]
pub fn props(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut input = parse_macro_input!(item as ItemImpl);
    let self_ty = &input.self_ty;

    let mut applies = Vec::new();
    let mut validates = Vec::new();
    let mut exposed = Vec::new();
    let mut host_only = Vec::new();

    for item in &mut input.items {
        let ImplItem::Fn(f) = item else { continue };
        let name = f.sig.ident.clone();
        // Match the LAST path segment, so `#[prop]` and `#[heca_grid_ui_macros::prop]` both count.
        // Matching only the bare ident silently demotes every qualified marker to host-only.
        let marker = f.attrs.iter().position(|a| {
            a.path()
                .segments
                .last()
                .is_some_and(|seg| seg.ident == "prop")
        });
        let Some(idx) = marker else {
            if !takes_self_by_value(f) {
                continue; // an accessor, not a builder
            }
            // A builder must be CLASSIFIED, never classified by omission. Silence used to mean
            // "host-only", which is how a capability goes missing: nobody decides, so nobody
            // notices. Requiring the decision is the whole point of this phase, one level down.
            let Some(idx) = f.attrs.iter().position(|a| {
                a.path()
                    .segments
                    .last()
                    .is_some_and(|s| s.ident == "host_only")
            }) else {
                return syn::Error::new_spanned(
                    &f.sig,
                    "this builder is neither `#[prop]` nor `#[host_only]`.\n\
                     Every builder must say which it is, because being left out silently is \
                     exactly how a widget capability becomes unreachable from a description.\n\
                     · `#[prop]` — a description may set it (scalars and enums-by-name).\n\
                     · `#[host_only(\"reason\")]` — it cannot come from static data: a closure \
                     (behaviour crosses as an Intent), a child (use `children`), or a live signal.",
                )
                .to_compile_error()
                .into();
            };
            f.attrs.remove(idx);
            host_only.push(name.to_string());
            continue;
        };
        let attr = f.attrs.remove(idx);
        // `#[prop]` takes NO arguments, and that is enforced rather than merely documented.
        // Any argument here would be a sequencing hint — `late`, `after = "x"` — and sequencing is
        // exactly what nobody should have to think about. Rejecting it at compile time stops the
        // concept being reintroduced one widget at a time.
        if !matches!(attr.meta, syn::Meta::Path(_)) {
            return syn::Error::new_spanned(
                attr,
                "`#[prop]` takes no arguments: properties are order-independent by construction. \
                 They are applied after children are attached, so a builder that clamps against \
                 its children already sees them. If two properties on a widget genuinely depend \
                 on each other, fix that widget's setters — do not add sequencing here.",
            )
            .to_compile_error()
            .into();
        }
        let key = name.to_string();
        let Some(arg) = f.sig.inputs.iter().nth(1) else {
            continue;
        };
        let conversion = match arg_conversion(arg) {
            Some(c) => c,
            None => continue,
        };
        let arm = quote! {
            #key => match #conversion {
                Some(v) => self.#name(v),
                None => self,
            },
        };
        validates.push(quote! { #key => (#conversion).is_some(), });
        exposed.push(key);
        applies.push(arm);
    }

    let expanded = quote! {
        #input

        impl ::heca_grid_ui::SetProp for #self_ty {
            const PROP_NAMES: &'static [&'static str] = &[#(#exposed),*];
            const HOST_ONLY_BUILDERS: &'static [&'static str] = &[#(#host_only),*];

            fn set_prop(self, key: &str, value: &::heca_grid_ui::PropInput) -> Self {
                match key { #(#applies)* _ => self }
            }

            fn accepts_prop(key: &str, value: &::heca_grid_ui::PropInput) -> bool {
                match key { #(#validates)* _ => false }
            }
        }
    };
    expanded.into()
}

/// True for `fn f(self, ..)` / `fn f(mut self, ..)` — i.e. the builder shape. Methods taking
/// `&self`/`&mut self` are accessors, not builders, and are not part of the property surface.
fn takes_self_by_value(f: &syn::ImplItemFn) -> bool {
    matches!(f.sig.inputs.first(), Some(syn::FnArg::Receiver(r)) if r.reference.is_none())
}

/// How a `heca_grid_ui::PropInput` becomes this builder's argument type. Returns `None` for argument types
/// that cannot come from static data (closures, boxed components) — those stay host-only even if
/// someone marks them, rather than generating code that would not compile.
fn arg_conversion(arg: &syn::FnArg) -> Option<proc_macro2::TokenStream> {
    let syn::FnArg::Typed(pat) = arg else {
        return None;
    };
    let ty: &Type = &pat.ty;
    // A value a builder converts (`impl Into<X>`), follows (`impl IntoLive<X>`) or may leave
    // unset (`impl IntoOption<X>`): static data
    // brings an `X`, read by `X` itself. The macro knows no type by name.
    if let Some(fixed) = bound_argument(ty) {
        return Some(quote!(<#fixed as ::heca_grid_ui::FromProp>::from_prop(value)));
    }
    let text = quote!(#ty).to_string().replace(' ', "");

    Some(match text.as_str() {
        // A name (`IntoName`) or what opens a surface (`IntoOpen`): traits over several shapes —
        // a name, an optional one, an action — whose one spelling in data is a text. They are not
        // a type `X` to read, so they keep this arm.
        t if t.contains("IntoName")
            // What opens a surface: from static data, the name of the action that opens it.
            || t.contains("IntoOpen") =>
        {
            quote!(value.as_text().map(::std::string::ToString::to_string))
        }
        t if t.starts_with('&') || t.contains("dyn") || t.contains("implFn") => return None,
        // Any other type answers for itself (`FromProp`): a flag, a number, a text, a colour, or an
        // enum by its variant's name. The macro knows no type by name.
        _ => quote!(<#ty as ::heca_grid_ui::FromProp>::from_prop(value)),
    })
}

/// **The `X` of `impl IntoLive<X>` / `impl Into<X>` / `impl IntoOption<X>`** — the type a
/// description brings — read from
/// the trait's own name and argument, never from the type's spelling.
fn bound_argument(ty: &Type) -> Option<Type> {
    let syn::Type::ImplTrait(bound) = ty else {
        return None;
    };
    let Some(syn::TypeParamBound::Trait(tr)) = bound.bounds.first() else {
        return None;
    };
    let last = tr.path.segments.last()?;
    if last.ident != "Into" && last.ident != "IntoLive" && last.ident != "IntoOption" {
        return None;
    }
    let syn::PathArguments::AngleBracketed(args) = &last.arguments else {
        return None;
    };
    match args.args.first() {
        Some(syn::GenericArgument::Type(fixed)) => Some(fixed.clone()),
        _ => None,
    }
}

/// Derive `from_prop_name` for a fieldless enum: `SpaceBetween` ⇒ `"space_between"`.
///
/// This is what keeps enum-valued properties from becoming the next hand-maintained list — add a
/// variant and its name is accepted, with no string table to update.
#[proc_macro_derive(PropName)]
pub fn derive_prop_name(item: TokenStream) -> TokenStream {
    let input = parse_macro_input!(item as DeriveInput);
    let name = &input.ident;
    let Data::Enum(data) = &input.data else {
        return quote! { compile_error!("PropName only applies to enums"); }.into();
    };

    let arms = data.variants.iter().filter_map(|v| {
        if !matches!(v.fields, Fields::Unit) {
            return None;
        }
        let ident = &v.ident;
        let snake = to_snake_case(&ident.to_string());
        Some(quote!(#snake => Some(Self::#ident),))
    });
    let names = data
        .variants
        .iter()
        .filter(|v| matches!(v.fields, Fields::Unit))
        .map(|v| {
            let s = to_snake_case(&v.ident.to_string());
            quote!(#s)
        });

    quote! {
        impl ::heca_grid_ui::PropName for #name {
            const VARIANT_NAMES: &'static [&'static str] = &[#(#names),*];
            fn from_prop_name(name: &str) -> Option<Self> {
                match name { #(#arms)* _ => None }
            }
        }
    }
    .into()
}

fn to_snake_case(camel: &str) -> String {
    let mut out = String::with_capacity(camel.len() + 4);
    for (i, ch) in camel.char_indices() {
        if ch.is_uppercase() {
            if i != 0 {
                out.push('_');
            }
            out.extend(ch.to_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// Marks a builder as part of the declarative surface. Consumed by [`macro@props`]; on its own it
/// expands to nothing, so a marked builder is an ordinary method to every other caller.
#[proc_macro_attribute]
pub fn prop(_attr: TokenStream, item: TokenStream) -> TokenStream {
    item
}

/// Marks a builder as deliberately **not** reachable from a description, with the reason.
///
/// The reason is the point. "Unmarked" is not a decision; this is. Legitimate cases are a closure
/// (behaviour crosses as an `Intent`), composed content (a description uses `children`), and a
/// builder bound to a live host signal.
#[proc_macro_attribute]
pub fn host_only(_attr: TokenStream, item: TokenStream) -> TokenStream {
    item
}

/// How a view's builder takes a property of type `ty`: a `LiveValue<T>` as anything that is one
/// (`impl IntoLive<T>` — a fixed value, a signal, a function), anything else as `impl Into<ty>`.
fn view_arg(ty: &syn::Type) -> (proc_macro2::TokenStream, proc_macro2::TokenStream) {
    if let Some(inner) = describe::live_type(ty) {
        return (
            quote! { impl ::heca_grid_ui::builders::IntoLive<#inner> },
            quote! { ::heca_grid_ui::builders::IntoLive::into_live },
        );
    }
    // An `Option<T>` property is set with a `T`: its builder means "this one", `None` being the
    // default it already has.
    if let syn::Type::Path(path) = ty
        && let Some(last) = path.path.segments.last()
        && last.ident == "Option"
        && let syn::PathArguments::AngleBracketed(args) = &last.arguments
        && let Some(syn::GenericArgument::Type(inner)) = args.args.first()
    {
        return (
            quote! { impl ::core::convert::Into<#inner> },
            quote! {
                (|value| {
                    ::core::option::Option::Some(<_ as ::core::convert::Into<#inner>>::into(value))
                })
            },
        );
    }
    (
        quote! { impl ::core::convert::Into<#ty> },
        quote! { ::core::convert::Into::into },
    )
}

/// **A component** — on its properties struct, it makes `T::new(required)` the way it is placed:
/// the node the library mounts and renders, taking `.key(..)`, `.area(..)`, `.grow(..)` like any
/// widget. A field marked `#[optional]` is left out of `new` (it starts at its `Default`) and set
/// with a builder of its own name, from the `<T>Props` trait this writes beside it.
///
/// `#[view(root)]` generates the same constructor and property builders for a native application
/// definition. Its constructor returns the properties themselves: `root.render(App::new(..))`
/// mounts a fresh view from them in each window. Regular `#[view]` returns a placed `Mounted<T>`.
///
/// ```ignore
/// #[heca_grid_ui::view]
/// #[derive(PartialEq)]
/// pub struct PaneTitle {
///     head: RowHead,
///     #[optional]
///     hint: Option<String>,
/// }
///
/// impl View for PaneTitle {
///     fn render(&self) -> impl Component { .. }
/// }
///
/// Row::new().child(PaneTitle::new(head).hint("ssh").grow(1.0))
/// ```
///
/// [`View`]: https://docs.rs/heca-grid-ui
#[proc_macro_attribute]
pub fn view(attr: TokenStream, item: TokenStream) -> TokenStream {
    let root = if attr.is_empty() {
        false
    } else {
        let mode = parse_macro_input!(attr as syn::Ident);
        if mode != "root" {
            return syn::Error::new_spanned(mode, "expected #[view] or #[view(root)]")
                .to_compile_error()
                .into();
        }
        true
    };
    let input = parse_macro_input!(item as syn::ItemStruct);
    let marker = root.then(|| quote!(#[__heca_root]));
    quote! {
        #[derive(::heca_grid_ui::__View)]
        #marker
        #input
    }
    .into()
}

/// A derive keeps the same fields visible to all companion derives, including aliased imports.
#[doc(hidden)]
#[proc_macro_derive(__View, attributes(optional, __heca_root))]
pub fn derive_view(item: TokenStream) -> TokenStream {
    let input = parse_macro_input!(item as syn::ItemStruct);
    let root = input.attrs.iter().any(|a| a.path().is_ident("__heca_root"));
    let syn::Fields::Named(fields) = &input.fields else {
        return syn::Error::new_spanned(&input, "a view's properties are named fields")
            .to_compile_error()
            .into();
    };
    let mut required = Vec::new();
    let mut optional = Vec::new();
    for field in &fields.named {
        let is_optional = field
            .attrs
            .iter()
            .any(|attr| attr.path().is_ident("optional"));
        let ident = field.ident.clone().expect("named field");
        let ty = field.ty.clone();
        if is_optional {
            optional.push((ident, ty));
        } else {
            required.push((ident, ty));
        }
    }
    let name = &input.ident;
    let vis = &input.vis;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let names = required.iter().chain(&optional).map(|(i, _)| i);
    let effect_fields = quote! {
        fn visit_effect_fields(&self, see: &mut dyn FnMut(&'static str, &dyn ::core::any::Any))
        where Self: 'static {
            #(see(stringify!(#names), &self.#names);)*
        }
    };
    let definition =
        lifecycle_codegen::definition(&input.generics, quote!(#name #ty_generics), effect_fields);
    let req_args = required.iter().map(|(i, t)| {
        let (arg, _) = view_arg(t);
        quote! { #i: #arg }
    });
    let req_names = required.iter().map(|(i, t)| {
        let (_, convert) = view_arg(t);
        quote! { #i: #convert(#i) }
    });
    let opt_names = optional.iter().map(|(i, _)| i);
    let new_doc = format!("A `{name}` from its required properties.");
    let target = if root {
        quote! { #name #ty_generics }
    } else {
        quote! { ::heca_grid_ui::component::Mounted<#name #ty_generics> }
    };
    let props = if optional.is_empty() {
        quote! {}
    } else {
        let trait_name = quote::format_ident!("{}Props", name);
        let trait_doc = format!("The optional properties of a placed `{name}`, one builder each.");
        let sigs = optional.iter().map(|(i, t)| {
            let (arg, _) = view_arg(t);
            quote! { fn #i(self, value: #arg) -> Self; }
        });
        let bodies = optional.iter().map(|(i, t)| {
            let (arg, convert) = view_arg(t);
            if root {
                quote! {
                    fn #i(mut self, value: #arg) -> Self {
                        self.#i = #convert(value);
                        self
                    }
                }
            } else {
                quote! {
                    fn #i(self, value: #arg) -> Self {
                        let value: #t = #convert(value);
                        self.with_props(move |props| props.#i = value)
                    }
                }
            }
        });
        quote! {
            #[doc = #trait_doc]
            #vis trait #trait_name: Sized {
                #(#sigs)*
            }
            impl #impl_generics #trait_name
                for #target #where_clause
            {
                #(#bodies)*
            }
        }
    };
    let props_value = quote! { Self {
        #(#req_names,)* #(#opt_names: ::core::default::Default::default(),)*
    }};
    let construct = if root {
        props_value
    } else {
        quote! { ::heca_grid_ui::component::Mounted::new(#props_value) }
    };
    quote! {
        #definition
        impl #impl_generics #name #ty_generics #where_clause {
            #[doc = #new_doc]
            #vis fn new(#(#req_args),*) -> #target {
                #construct
            }
        }
        #props
    }
    .into()
}
