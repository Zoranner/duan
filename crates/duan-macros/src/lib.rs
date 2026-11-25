use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{format_ident, quote, ToTokens};
use syn::{
    parse_macro_input, parse_quote, Attribute, Data, DeriveInput, Error, Fields, GenericArgument,
    Ident, ImplItem, ItemImpl, LitFloat, LitInt, LitStr, Path, PathArguments, Result, Type,
};

#[proc_macro_derive(Component, attributes(component, field))]
pub fn derive_component(input: TokenStream) -> TokenStream {
    expand_component(parse_macro_input!(input as DeriveInput)).into_compile_result()
}

#[proc_macro_derive(Event, attributes(event))]
pub fn derive_event(input: TokenStream) -> TokenStream {
    expand_event(parse_macro_input!(input as DeriveInput)).into_compile_result()
}

#[proc_macro_attribute]
pub fn component(args: TokenStream, input: TokenStream) -> TokenStream {
    expand_component_with_args(args.into(), parse_macro_input!(input as DeriveInput))
        .into_compile_result()
}

#[proc_macro_attribute]
pub fn event(args: TokenStream, input: TokenStream) -> TokenStream {
    expand_event_with_args(args.into(), parse_macro_input!(input as DeriveInput))
        .into_compile_result()
}

#[proc_macro_attribute]
pub fn entity(args: TokenStream, input: TokenStream) -> TokenStream {
    expand_entity(args.into(), parse_macro_input!(input as ItemImpl)).into_compile_result()
}

#[proc_macro_attribute]
pub fn domain(args: TokenStream, input: TokenStream) -> TokenStream {
    expand_domain(args.into(), parse_macro_input!(input as ItemImpl)).into_compile_result()
}

#[proc_macro_attribute]
pub fn reaction(args: TokenStream, input: TokenStream) -> TokenStream {
    expand_reaction(args.into(), parse_macro_input!(input as ItemImpl)).into_compile_result()
}

#[proc_macro_attribute]
pub fn observer(args: TokenStream, input: TokenStream) -> TokenStream {
    expand_observer(args.into(), parse_macro_input!(input as ItemImpl)).into_compile_result()
}

struct MacroOutput(Result<TokenStream2>);

impl MacroOutput {
    fn into_compile_result(self) -> TokenStream {
        match self.0 {
            Ok(tokens) => tokens.into(),
            Err(error) => error.to_compile_error().into(),
        }
    }
}

#[derive(Default)]
struct ItemArgs {
    id: Option<LitStr>,
    label: Option<LitStr>,
    description: Option<LitStr>,
    display_name: Option<LitStr>,
    kind: Option<LitStr>,
    components: Vec<Path>,
    writes: Vec<Path>,
    reads: Vec<Path>,
    after: Vec<Path>,
    event: Option<Path>,
}

#[derive(Default)]
struct FieldArgs {
    label: Option<LitStr>,
    default: Option<DefaultValue>,
    range: Option<(TokenStream2, TokenStream2)>,
    unit: Option<LitStr>,
    control: Option<LitStr>,
    order: Option<LitInt>,
}

enum DefaultValue {
    Bool(bool),
    Integer(LitInt),
    Float(LitFloat),
    Text(LitStr),
}

fn expand_component(input: DeriveInput) -> MacroOutput {
    MacroOutput((|| {
        let args = parse_item_args(&input.attrs, "component")?;
        expand_component_tokens(input, args, false)
    })())
}

fn expand_event(input: DeriveInput) -> MacroOutput {
    MacroOutput((|| {
        let args = parse_item_args(&input.attrs, "event")?;
        expand_event_tokens(input, args, false)
    })())
}

fn expand_component_with_args(args: TokenStream2, input: DeriveInput) -> MacroOutput {
    MacroOutput((|| {
        expand_component_tokens(input, parse_item_args_tokens(args)?, true)
    })())
}

fn expand_event_with_args(args: TokenStream2, input: DeriveInput) -> MacroOutput {
    MacroOutput((|| {
        expand_event_tokens(input, parse_item_args_tokens(args)?, true)
    })())
}

fn expand_component_tokens(
    mut input: DeriveInput,
    args: ItemArgs,
    include_input: bool,
) -> Result<TokenStream2> {
    strip_attr(&mut input.attrs, "component");
    let name = input.ident.clone();
    let id = required_lit(&args.id, "component id")?;
    let kind = required_lit(&args.kind, "component kind")?;
    let component_impl = match kind.value().as_str() {
        "belief" => quote! { ::duan::belief!(#name); },
        "intent" => quote! { ::duan::intent!(#name); },
        "reality" => quote! { ::duan::reality!(#name); },
        other => {
            return Err(Error::new(
                kind.span(),
                format!("unknown component kind `{other}`"),
            ))
        }
    };
    let fields = component_schema_fields(&input.data)?;
    strip_field_attr(&mut input.data, "field");
    let projection = if kind.value() == "belief" {
        quote! {}
    } else {
        component_projection_tokens(&name, &input.data)?
    };
    let original = include_input.then(|| quote! { #input });
    let display = item_display_methods(&args);

    Ok(quote! {
        #original

        impl #name {
            pub const ITEM_ID: &'static str = concat!(env!("CARGO_PKG_NAME"), "/", #id);

            pub fn schema() -> ::duan::packages::Schema {
                ::duan::packages::Schema::new()
                    #(#fields)*
            }

            pub fn catalog_item() -> ::duan::packages::PackageItemKind {
                <Self as ::duan::packages::CatalogItem>::catalog_item()
            }
        }

        impl ::duan::packages::CatalogItem for #name {
            const ITEM_ID: &'static str = #name::ITEM_ID;

            fn catalog_item() -> ::duan::packages::PackageItemKind {
                ::duan::packages::PackageItemKind::component(
                    ::duan::packages::ComponentDescriptor::new(
                        ::duan::packages::ItemId::new(Self::ITEM_ID).expect("valid item id"),
                        #name::schema(),
                    )
                    #(#display)*
                )
            }
        }

        #component_impl
        #projection
        ::duan::packages::submit_item!(#name::catalog_item);
    })
}

fn expand_event_tokens(
    mut input: DeriveInput,
    args: ItemArgs,
    include_input: bool,
) -> Result<TokenStream2> {
    strip_attr(&mut input.attrs, "event");
    let name = input.ident.clone();
    let id = required_lit(&args.id, "event id")?;
    let original = include_input.then(|| quote! { #input });
    let display = item_display_methods(&args);
    let projection = event_projection_tokens(&name, &input.data)?;

    Ok(quote! {
        #original

        impl #name {
            pub const ITEM_ID: &'static str = concat!(env!("CARGO_PKG_NAME"), "/", #id);

            pub fn catalog_item() -> ::duan::packages::PackageItemKind {
                <Self as ::duan::packages::CatalogItem>::catalog_item()
            }
        }

        impl ::duan::packages::CatalogItem for #name {
            const ITEM_ID: &'static str = #name::ITEM_ID;

            fn catalog_item() -> ::duan::packages::PackageItemKind {
                ::duan::packages::PackageItemKind::event(
                    ::duan::packages::EventDescriptor::new(
                        ::duan::packages::ItemId::new(Self::ITEM_ID).expect("valid item id")
                    )
                    #(#display)*
                )
            }
        }

        impl ::duan::Event for #name {
            fn event_name(&self) -> &'static str {
                Self::ITEM_ID
            }
        }

        #projection
        ::duan::packages::submit_item!(#name::catalog_item);
    })
}

fn expand_entity(args: TokenStream2, input: ItemImpl) -> MacroOutput {
    MacroOutput((|| {
        let parsed = parse_item_args_tokens(args)?;
        let id = required_lit(&parsed.id, "entity id")?;
        let ty = impl_self_ty(&input)?.clone();
        let name = type_ident(&ty)?.clone();
        let component_ids = parsed.components.iter().map(item_id_for_path);
        let display = item_display_methods(&parsed);
        let mut input = input;
        input.items.push(parse_quote! {
            fn type_id() -> &'static str {
                Self::ITEM_ID
            }
        });

        Ok(quote! {
            #input

        impl #ty {
            pub const ITEM_ID: &'static str = concat!(env!("CARGO_PKG_NAME"), "/", #id);

            pub fn catalog_item() -> ::duan::packages::PackageItemKind {
                <Self as ::duan::packages::CatalogItem>::catalog_item()
            }
        }

        impl ::duan::packages::CatalogItem for #ty {
            const ITEM_ID: &'static str = #ty::ITEM_ID;

            fn catalog_item() -> ::duan::packages::PackageItemKind {
                let descriptor = ::duan::packages::EntityDescriptor::new(
                    ::duan::packages::ItemId::new(Self::ITEM_ID).expect("valid item id")
                )
                #(.component(#component_ids))*
                #(#display)*;

                    ::duan::packages::PackageItemKind::entity(descriptor)
                }
            }

            ::duan::packages::submit_item!(#name::catalog_item);
        })
    })())
}

fn expand_domain(args: TokenStream2, mut input: ItemImpl) -> MacroOutput {
    MacroOutput((|| {
        let parsed = parse_item_args_tokens(args)?;
        let id = required_lit(&parsed.id, "domain id")?;
        let ty = impl_self_ty(&input)?.clone();
        let name = type_ident(&ty)?.clone();
        let writes = type_set(&parsed.writes);
        let reads = type_set(&parsed.reads);
        let after = domain_set(&parsed.after);
        ensure_assoc_type(&mut input, "Writes", writes);
        ensure_assoc_type(&mut input, "Reads", reads);
        ensure_assoc_type(&mut input, "After", after);
        let write_ids = parsed.writes.iter().map(item_id_for_path);
        let read_ids = parsed.reads.iter().map(item_id_for_path);
        let after_ids = parsed.after.iter().map(item_id_for_path);
        let display = item_display_methods(&parsed);

        Ok(quote! {
            #input

        impl #ty {
            pub const ITEM_ID: &'static str = concat!(env!("CARGO_PKG_NAME"), "/", #id);

            pub fn catalog_item() -> ::duan::packages::PackageItemKind {
                <Self as ::duan::packages::CatalogItem>::catalog_item()
            }
        }

        impl ::duan::packages::CatalogItem for #ty {
            const ITEM_ID: &'static str = #ty::ITEM_ID;

            fn catalog_item() -> ::duan::packages::PackageItemKind {
                let descriptor = ::duan::packages::RegistrationDescriptor::new(
                    ::duan::packages::ItemId::new(Self::ITEM_ID).expect("valid item id")
                )
                #(.write(#write_ids))*
                #(.read(#read_ids))*
                    #(.after_dependency(#after_ids))*
                    #(#display)*;

                    ::duan::packages::PackageItemKind::domain(descriptor)
                }
            }

            ::duan::packages::submit_item!(#name::catalog_item);
        })
    })())
}

fn expand_reaction(args: TokenStream2, input: ItemImpl) -> MacroOutput {
    expand_handler(args, input, HandlerKind::Reaction)
}

fn expand_observer(args: TokenStream2, input: ItemImpl) -> MacroOutput {
    expand_handler(args, input, HandlerKind::Observer)
}

enum HandlerKind {
    Reaction,
    Observer,
}

fn expand_handler(args: TokenStream2, input: ItemImpl, kind: HandlerKind) -> MacroOutput {
    MacroOutput((|| {
        let parsed = parse_item_args_tokens(args)?;
        let id = required_lit(&parsed.id, "handler id")?;
        let ty = impl_self_ty(&input)?.clone();
        let name = type_ident(&ty)?.clone();
        let event_dependency = parsed
            .event
            .as_ref()
            .map(item_id_for_path)
            .map(|event_id| quote! { .event_binding(#event_id) });
        let display = item_display_methods(&parsed);
        let constructor = match kind {
            HandlerKind::Reaction => quote! { reaction },
            HandlerKind::Observer => quote! { observer },
        };

        Ok(quote! {
            #input

        impl #ty {
            pub const ITEM_ID: &'static str = concat!(env!("CARGO_PKG_NAME"), "/", #id);

            pub fn catalog_item() -> ::duan::packages::PackageItemKind {
                <Self as ::duan::packages::CatalogItem>::catalog_item()
            }
        }

        impl ::duan::packages::CatalogItem for #ty {
            const ITEM_ID: &'static str = #ty::ITEM_ID;

            fn catalog_item() -> ::duan::packages::PackageItemKind {
                let descriptor = ::duan::packages::RegistrationDescriptor::new(
                    ::duan::packages::ItemId::new(Self::ITEM_ID).expect("valid item id")
                )
                #event_dependency
                #(#display)*;

                    ::duan::packages::PackageItemKind::#constructor(descriptor)
                }
            }

            ::duan::packages::submit_item!(#name::catalog_item);
        })
    })())
}

fn parse_item_args(attrs: &[Attribute], name: &str) -> Result<ItemArgs> {
    let mut output = ItemArgs::default();
    for attr in attrs {
        if attr.path().is_ident(name) {
            parse_item_attr(attr, &mut output)?;
        }
    }
    Ok(output)
}

fn parse_item_args_tokens(tokens: TokenStream2) -> Result<ItemArgs> {
    let attr: Attribute = parse_quote!(#[duan_tmp(#tokens)]);
    let mut output = ItemArgs::default();
    parse_item_attr(&attr, &mut output)?;
    Ok(output)
}

fn parse_item_attr(attr: &Attribute, output: &mut ItemArgs) -> Result<()> {
    attr.parse_nested_meta(|meta| {
        if meta.path.is_ident("id") {
            let id: LitStr = meta.value()?.parse()?;
            validate_item_id_segment(&id)?;
            output.id = Some(id);
        } else if meta.path.is_ident("label") {
            output.label = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("description") {
            output.description = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("display_name") || meta.path.is_ident("display") {
            output.display_name = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("kind") {
            output.kind = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("event") {
            output.event = Some(meta.value()?.parse()?);
        } else if meta.path.is_ident("components") {
            meta.parse_nested_meta(|nested| {
                output.components.push(nested.path);
                Ok(())
            })?;
        } else if meta.path.is_ident("writes") {
            meta.parse_nested_meta(|nested| {
                output.writes.push(nested.path);
                Ok(())
            })?;
        } else if meta.path.is_ident("reads") {
            meta.parse_nested_meta(|nested| {
                output.reads.push(nested.path);
                Ok(())
            })?;
        } else if meta.path.is_ident("after") {
            meta.parse_nested_meta(|nested| {
                output.after.push(nested.path);
                Ok(())
            })?;
        }
        Ok(())
    })
}

fn validate_item_id_segment(id: &LitStr) -> Result<()> {
    let value = id.value();
    let valid = !value.is_empty()
        && !value.starts_with('-')
        && !value.ends_with('-')
        && !value.contains("--")
        && value
            .bytes()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-'));

    if valid {
        return Ok(());
    }

    Err(syn::Error::new(
        id.span(),
        format!(
            "invalid item id `{value}`; expected a lowercase kebab-case segment using a-z, 0-9, and single hyphens"
        ),
    ))
}

fn item_display_methods(args: &ItemArgs) -> Vec<TokenStream2> {
    let mut methods = Vec::new();
    if let Some(label) = &args.label {
        methods.push(quote! { .label(#label) });
    }
    if let Some(description) = &args.description {
        methods.push(quote! { .description(#description) });
    }
    if let Some(display_name) = &args.display_name {
        methods.push(quote! { .display_name(#display_name) });
    }
    methods
}

fn component_schema_fields(data: &Data) -> Result<Vec<TokenStream2>> {
    let Data::Struct(data) = data else {
        return Err(Error::new(
            Span::call_site(),
            "Component can only be derived for structs",
        ));
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(Error::new(
            Span::call_site(),
            "Component schema requires named fields",
        ));
    };

    fields
        .named
        .iter()
        .map(|field| {
            let ident = field
                .ident
                .as_ref()
                .ok_or_else(|| Error::new_spanned(field, "field must be named"))?;
            let name = ident.to_string();
            let args = parse_field_args(&field.attrs)?;
            let kind = primitive_kind(&field.ty)?;
            let mut metadata = Vec::new();

            if let Some(default) = args.default {
                let value = default_value(default);
                metadata.push(quote! { .default(#value) });
            }
            if let Some((min, max)) = args.range {
                metadata
                    .push(quote! { .range(::duan::packages::Range::new(Some(#min), Some(#max))) });
            }
            if let Some(unit) = args.unit {
                metadata.push(quote! { .unit(::duan::packages::Unit::new(#unit)) });
            }

            let mut display = Vec::new();
            if let Some(label) = args.label {
                display.push(quote! { .label(#label) });
            }
            if let Some(control) = args.control {
                display.push(quote! { .control(#control) });
            }
            if let Some(order) = args.order {
                display.push(quote! { .order(#order) });
            }
            if !display.is_empty() {
                metadata.push(
                    quote! { .display(::duan::packages::DisplayMetadata::new() #(#display)*) },
                );
            }

            Ok(quote! {
                .field(#name, ::duan::packages::FieldSchema::new(#kind) #(#metadata)*)
            })
        })
        .collect()
}

fn strip_attr(attrs: &mut Vec<Attribute>, name: &str) {
    attrs.retain(|attr| !attr.path().is_ident(name));
}

fn strip_field_attr(data: &mut Data, name: &str) {
    let Data::Struct(data) = data else {
        return;
    };
    let Fields::Named(fields) = &mut data.fields else {
        return;
    };
    for field in &mut fields.named {
        strip_attr(&mut field.attrs, name);
    }
}

fn parse_field_args(attrs: &[Attribute]) -> Result<FieldArgs> {
    let mut output = FieldArgs::default();
    for attr in attrs {
        if !attr.path().is_ident("field") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("label") {
                output.label = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("default") {
                let value = meta.value()?;
                if value.peek(LitStr) {
                    output.default = Some(DefaultValue::Text(value.parse()?));
                } else if value.peek(syn::LitBool) {
                    output.default = Some(DefaultValue::Bool(value.parse::<syn::LitBool>()?.value));
                } else if value.peek(LitFloat) {
                    output.default = Some(DefaultValue::Float(value.parse()?));
                } else {
                    output.default = Some(DefaultValue::Integer(value.parse()?));
                }
            } else if meta.path.is_ident("range") {
                let value = meta.value()?;
                let range: syn::ExprRange = value.parse()?;
                if !matches!(range.limits, syn::RangeLimits::Closed(_)) {
                    return Err(Error::new_spanned(range, "range must use `..=`"));
                }
                let range_span = range.to_token_stream();
                let Some(start) = range.start else {
                    return Err(Error::new_spanned(
                        range_span,
                        "range must include a start value",
                    ));
                };
                let Some(end) = range.end else {
                    return Err(Error::new_spanned(start, "range must include an end value"));
                };
                output.range = Some((start.to_token_stream(), end.to_token_stream()));
            } else if meta.path.is_ident("unit") {
                output.unit = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("control") {
                output.control = Some(meta.value()?.parse()?);
            } else if meta.path.is_ident("order") {
                output.order = Some(meta.value()?.parse()?);
            }
            Ok(())
        })?;
    }
    Ok(output)
}

fn component_projection_tokens(name: &Ident, data: &Data) -> Result<TokenStream2> {
    let projector = format_ident!("__DuanComponentProjectorFor{}", name);
    let factory = format_ident!(
        "__duan_component_projector_for_{}",
        name.to_string().to_lowercase()
    );
    let Data::Struct(data) = data else {
        return Err(Error::new_spanned(
            name,
            "Component projection requires a struct",
        ));
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(Error::new_spanned(
            name,
            "Component projection requires named fields",
        ));
    };
    let inserts: Vec<_> = fields
        .named
        .iter()
        .map(|field| {
            let ident = field.ident.as_ref().expect("named field");
            let key = ident.to_string();
            quote! {
                __mapping.insert(
                    ::duan::packages::Value::from(#key),
                    ::duan::packages::ProjectValue::project_value(&__component.#ident),
                );
            }
        })
        .collect();

    Ok(quote! {
        #[doc(hidden)]
        #[allow(non_camel_case_types)]
        struct #projector;

        impl ::duan::packages::ComponentProjector for #projector {
            fn item_id(&self) -> &'static str {
                #name::ITEM_ID
            }

            fn project(
                &self,
                world: &::duan::World,
                entity: ::duan::EntityId,
            ) -> ::core::option::Option<::duan::packages::Value> {
                let __component = world.get::<#name>(entity)?;
                let mut __fields =
                    ::duan::packages::Value::Mapping(::core::default::Default::default());
                if let ::core::option::Option::Some(__mapping) = __fields.as_mapping_mut() {
                    #(#inserts)*
                }
                ::core::option::Option::Some(__fields)
            }
        }

        #[doc(hidden)]
        fn #factory() -> ::std::boxed::Box<dyn ::duan::packages::ComponentProjector> {
            ::std::boxed::Box::new(#projector)
        }

        ::duan::packages::__inventory::submit! {
            ::duan::packages::ProjectionRegistration::component(#factory)
        }
    })
}

fn event_projection_tokens(name: &Ident, data: &Data) -> Result<TokenStream2> {
    let observer = format_ident!("__DuanEventObserverFor{}", name);
    let projector = format_ident!("__DuanEventProjectorFor{}", name);
    let factory = format_ident!(
        "__duan_event_projector_for_{}",
        name.to_string().to_lowercase()
    );
    let inserts: Vec<_> = match data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) => fields
                .named
                .iter()
                .map(|field| {
                    let ident = field.ident.as_ref().expect("named field");
                    let key = ident.to_string();
                    quote! {
                        __mapping.insert(
                            ::duan::packages::Value::from(#key),
                            ::duan::packages::ProjectValue::project_value(&event.#ident),
                        );
                    }
                })
                .collect(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };

    Ok(quote! {
        #[doc(hidden)]
        #[allow(non_camel_case_types)]
        struct #observer {
            sink: ::std::sync::Arc<dyn ::duan::packages::EventSink>,
        }

        impl ::duan::Observer<#name> for #observer {
            fn observe(&mut self, event: &#name, _world: &::duan::World) {
                let mut __payload =
                    ::duan::packages::Value::Mapping(::core::default::Default::default());
                if let ::core::option::Option::Some(__mapping) = __payload.as_mapping_mut() {
                    #(#inserts)*
                }
                self.sink.record(#name::ITEM_ID, __payload);
            }
        }

        #[doc(hidden)]
        #[allow(non_camel_case_types)]
        struct #projector;

        impl ::duan::packages::EventProjector for #projector {
            fn item_id(&self) -> &'static str {
                #name::ITEM_ID
            }

            fn install(
                &self,
                builder: ::duan::WorldBuilder,
                sink: ::std::sync::Arc<dyn ::duan::packages::EventSink>,
            ) -> ::duan::WorldBuilder {
                builder.observe::<#name>(#observer { sink })
            }
        }

        #[doc(hidden)]
        fn #factory() -> ::std::boxed::Box<dyn ::duan::packages::EventProjector> {
            ::std::boxed::Box::new(#projector)
        }

        ::duan::packages::__inventory::submit! {
            ::duan::packages::ProjectionRegistration::event(#factory)
        }
    })
}

fn primitive_kind(ty: &Type) -> Result<TokenStream2> {
    if type_is_ident(ty, "bool") {
        Ok(quote! { ::duan::packages::PrimitiveKind::Bool })
    } else if type_is_ident(ty, "i64")
        || type_is_ident(ty, "i32")
        || type_is_ident(ty, "i16")
        || type_is_ident(ty, "i8")
        || type_is_ident(ty, "isize")
        || type_is_ident(ty, "u64")
        || type_is_ident(ty, "u32")
        || type_is_ident(ty, "u16")
        || type_is_ident(ty, "u8")
        || type_is_ident(ty, "usize")
    {
        Ok(quote! { ::duan::packages::PrimitiveKind::Integer })
    } else if type_is_ident(ty, "f64") || type_is_ident(ty, "f32") {
        Ok(quote! { ::duan::packages::PrimitiveKind::Float })
    } else if type_is_ident(ty, "String") || type_is_ident(ty, "str") {
        Ok(quote! { ::duan::packages::PrimitiveKind::Text })
    } else {
        Err(Error::new_spanned(
            ty,
            "unsupported component field type for generated schema",
        ))
    }
}

fn default_value(value: DefaultValue) -> TokenStream2 {
    match value {
        DefaultValue::Bool(value) => quote! { ::duan::packages::PrimitiveValue::Bool(#value) },
        DefaultValue::Integer(value) => {
            quote! { ::duan::packages::PrimitiveValue::Integer(#value) }
        }
        DefaultValue::Float(value) => quote! { ::duan::packages::PrimitiveValue::Float(#value) },
        DefaultValue::Text(value) => {
            quote! { ::duan::packages::PrimitiveValue::Text(#value.to_owned()) }
        }
    }
}

fn type_is_ident(ty: &Type, expected: &str) -> bool {
    let Type::Path(path) = ty else {
        return false;
    };
    path.path
        .segments
        .last()
        .is_some_and(|segment| segment.ident == expected)
}

fn required_lit(value: &Option<LitStr>, name: &str) -> Result<LitStr> {
    value
        .clone()
        .ok_or_else(|| Error::new(Span::call_site(), format!("missing {name}")))
}

fn impl_self_ty(input: &ItemImpl) -> Result<&Type> {
    Ok(input.self_ty.as_ref())
}

fn type_ident(ty: &Type) -> Result<&Ident> {
    let Type::Path(path) = ty else {
        return Err(Error::new_spanned(ty, "expected concrete type"));
    };
    path.path
        .segments
        .last()
        .map(|segment| &segment.ident)
        .ok_or_else(|| Error::new_spanned(ty, "expected concrete type"))
}

fn type_set(paths: &[Path]) -> TokenStream2 {
    let items = paths.iter();
    quote! { ::duan::component_set!(#(#items),*) }
}

fn domain_set(paths: &[Path]) -> TokenStream2 {
    let items = paths.iter();
    quote! { ::duan::domain_set!(#(#items),*) }
}

fn ensure_assoc_type(input: &mut ItemImpl, name: &str, ty: TokenStream2) {
    let ident = Ident::new(name, Span::call_site());
    let exists = input
        .items
        .iter()
        .any(|item| matches!(item, ImplItem::Type(item_type) if item_type.ident == ident));

    if !exists {
        input.items.insert(0, parse_quote! { type #ident = #ty; });
    }
}

fn item_id_for_path(path: &Path) -> TokenStream2 {
    let path = path.to_token_stream();
    quote! {
        ::duan::packages::ItemId::new(<#path>::ITEM_ID).expect("valid item id")
    }
}

#[allow(dead_code)]
fn _first_generic_arg(path: &Path) -> Option<&GenericArgument> {
    path.segments
        .last()
        .and_then(|segment| match &segment.arguments {
            PathArguments::AngleBracketed(args) => args.args.first(),
            _ => None,
        })
}
