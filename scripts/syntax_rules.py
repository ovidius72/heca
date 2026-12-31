"""Line-level authoring rules and the paths to which each rule applies."""

import re

# Where the library builds the machinery the rules point to. Code here is how a builder, a layout
# pass or the reactive system is written, not a use of them.
MACHINERY = (
    "heca-grid-ui/src/runtime.rs",
    # The runs behind a moving value: what a widget's base keeps and the frame walk steps.
    "heca-grid-ui/src/animation/run.rs",
    "heca-grid-ui/src/builders/",
    "heca-grid-ui/src/component/",
    "heca-grid-ui/src/layout/",
    "heca-grid-ui/src/scene/",
    "heca-grid-ui/src/style/",
    "heca-grid-ui-macros/",
)

# Where widgets and components are written: the code a number in a constant must not hide in.
UI_CODE = (
    "heca-grid-ui/src/widgets/",
    "heca/src/chrome/",
    "heca/src/components/",
    "heca/src/providers/",
    "heca-view-realize/src/",
    "heca-renderer/examples/",
)

# The app's surfaces: components, their controllers and the providers that feed them.
UI_SURFACES = ("heca/src/components/", "heca/src/chrome/", "heca/src/providers/")

# Where numbers and colours are supposed to live.
THEME = ("heca-theme/",)

# The builders that take a space: in a string a bare number is a step of Tailwind's spacing scale
# (`.gap("2")`), so only an unquoted number is a pixel there.
SPACE_BUILDERS = (
    "gap|row_gap|column_gap|"
    "padding|padding_x|padding_y|padding_top|padding_bottom|padding_left|padding_right|"
    "margin|margin_x|margin_y"
)
SIZE_BUILDERS = (
    "width|height|min_width|min_height|max_width|max_height|" + SPACE_BUILDERS + "|radius|font_size|border_width"
)
OTHER_SIZE_BUILDERS = "width|height|min_width|min_height|max_width|max_height|radius|font_size|border_width"

# A number that is not zero.
NUMBER = r"-?(0*[1-9]\d*(\.\d+)?|0*\.\d*[1-9]\d*)"

LIFECYCLE_HOOK = r"on_(?:mount|appear|disappear|unmount)"

MULTILINE_RULES = [
    (
        "wrapper-constructor-child",
        re.compile(
            r"\b(?:KeyHint|KeyHintGroup|FocusScope|Resizable)\s*::\s*new\s*\(\s*[^)\s]"
            r"|\bTooltip\s*::\s*(?:new|new_signal)\s*\("
        ),
        "attach wrapper and `Resizable` content with `.child(..)`; use `Tooltip::from(text)` for "
        "tooltip text",
    ),
]

RULES = [
    (
        "plain-fill",
        # A fill with no border, a zero radius and no glow, spelled out by hand.
        re.compile(r"\.rect\([^;]*None,\s*0(\.0)?,\s*None\s*\)"),
        "a plain square fill — write `cx.fill(rect, color)`, the one spelling of it",
        (),
    ),
    (
        "child-by-position",
        # Any index into `children` — a digit, a named constant or a variable — and `get`, `nth`,
        # `first`, `last`: a named index is still a position, wrong as soon as a part is inserted.
        re.compile(
            r"children\s*\[|children\.(get|get_mut)\(|children\.(first|last)(_mut)?\(\)"
            r"|children\.iter(_mut)?\(\)\.nth\("
        ),
        "a child found by its position — a widget names the parts it holds (`.area(..)`, or a "
        "declared slot filled with `.child_in_slot(..)`) and finds them by name; a walk along a recorded path uses "
        "`node_at` / `nodes_on_path` / `child_on_path`",
        MACHINERY,
    ),
    (
        "hand-style",
        # The receiver is another widget: not `self`, and not the widget's own `base` — that is
        # `own-style-by-hand`, below.
        re.compile(
            r"(?<![\w.])(?!self\b|base\b)([a-z_][a-z0-9_]*)(\(\))?(\.as_mut\(\))?"
            r"\.(authored_style_mut\(\)|(base_mut\(\)\.)?style\.layout\.\w+\s*=[^=])"
        ),
        "another widget's style written by hand — that widget needs a builder that takes the "
        "value (fixed or changing); if it has none, build it",
        MACHINERY,
    ),
    (
        "own-style-by-hand",
        # A widget writing its OWN style field by field (`base.style.layout.gap = ..`) instead of
        # declaring it with the builder every caller uses. The library's own machinery (the layout
        # pass, `Base`'s constructors) is exempt through MACHINERY.
        re.compile(r"\b(?:base\.style|authored_style)\.(?:layout|visual)\.\w+\s*=(?!=)"),
        "the widget's own style written by hand — declare it with the builder after `Self { .. }` "
        "(`.direction(..)`, `.align(..)`, `.gap(..)`, `.padding(..)` …), as any caller would; a value "
        "worked out at layout time is a live value handed to the builder once",
        MACHINERY,
    ),
    (
        "hand-wiring",
        re.compile(r"\bcreate_effect\s*\("),
        "an effect that copies one value into another by hand — pass a value that changes to the "
        "widget's builder instead; if the builder does not take one, build that",
        MACHINERY + ("heca-reactive/src/",),
    ),
    (
        "number-in-layout",
        re.compile(
            # Zero is not a size but "may shrink to nothing" (`min_width(0.0)`), so it passes.
            # `"1em"` exactly is "as tall as the line of text" — the CSS idiom for an icon in a line —
            # and is not a size someone tuned; any other em is a pixel in disguise.
            r"\.(" + OTHER_SIZE_BUILDERS + r")\(\s*(" + NUMBER + r"|\"(?!1em\")" + NUMBER + r"|Length::Px\(\s*" + NUMBER + r")"
            r"|\.(" + SPACE_BUILDERS + r")\(\s*(" + NUMBER + r"|\"" + NUMBER + r"px\"|Length::Px\(\s*" + NUMBER + r")"
            r"|Length::Px\(\s*" + NUMBER + r"|\"100%\""
        ),
        "a size written as a number — sizes come from the theme (`Spacing::S2`, a size variant, a "
        "theme value) or fill what holds them (`fill_parent()`)",
        MACHINERY + THEME,
    ),
    (
        "colour-by-hand",
        re.compile(r"Color::(rgb|rgba|from_rgb|from_rgba|from_hex)\s*\(|\"#[0-9a-fA-F]{6}([0-9a-fA-F]{2})?\""),
        "a colour written by hand — colours come from the theme",
        MACHINERY + THEME,
    ),
    (
        "write-from-outside",
        re.compile(r"\.(state|nav_state|active_state|\w+_signal)\(\)\s*\.(set|update)\s*\("),
        "a widget's state written from outside — give the widget the value once through its "
        "builder (fixed or live); a value the user changes is the caller's and the widget writes it back",
        MACHINERY,
    ),
    (
        "type-tagged-change",
        # A typed `on_change(|value| ..)` is the controlled-input model; what is wrong is a payload
        # the listener has to unpack by its tag. `SignalData::String` stays for `Input::on_submit`.
        re.compile(r"\bSignalData::(?!String\b)|\bFn\(Action\)"),
        "a change reported with a type tag to unpack — hand the widget the caller's value "
        "(`.selected(signal)`, `.on(signal)` …) and hear the user's change as the typed value: "
        "`.on_change(|i: usize| ..)`",
        MACHINERY,
    ),
    (
        "per-frame-step",
        # The widget's own hooks (`advance(&mut self, dt: f32)`, `own_redraw(&self)`), not every
        # function that happens to be called `advance` (a clock, a focus move, a layout motion).
        re.compile(
            r"\bfn\s+advance\s*\(\s*&mut\s+self\s*,\s*_?\w+\s*:\s*f32\s*\)"
            r"|\bfn\s+own_redraw\s*\(\s*&self\s*\)"
        ),
        "per-frame code in a widget — follow values through builders and animate with the "
        "library's service; the per-frame walk is the library's",
        MACHINERY,
    ),
    (
        "manual-lifecycle",
        re.compile(
            rf"(?:\.|::){LIFECYCLE_HOOK}\s*\(|\.on\s*\(\s*\"{LIFECYCLE_HOOK}\""
            r"|\b(?:Event|EventKind|ViewEvent)::(?:Mount|Appear|Disappear|Unmount)\b"
            r"|\bProvider::on_activate\b|\bprovider\s*\.\s*on_activate\s*\("
            r"|\bfn\s+on_activate\s*\(\s*&mut\s+self\s*,\s*\w+\s*:\s*&(?:\w+::)*ChromeCtx\b"
        ),
        "declare the owner's hooks in #[lifecycle] impl; only the runtime invokes them. "
        "Provider::on_activate and lifecycle event bindings are not authoring APIs",
        MACHINERY,
    ),
    (
        "poll-pinned",
        re.compile(r"(?:\.|::|\bfn\s+)(?:take_reveal|scroll_facts)\s*\("),
        "a pinned widget follows pin.facts() and explicitly asks pin.reveal(edge); "
        "a region does not poll its children",
        (),
    ),
    (
        "manual-render",
        re.compile(r"\bKeyed::new\s*\(|\.on_props\s*(::<[^>]*>)?\s*\(|\.set_props\s*\("),
        "a manual render path — give the component its values once; the library keeps it in step",
        MACHINERY,
    ),
    (
        "per-frame-push",
        re.compile(r"\bselect_key_in_scope\s*\("),
        "state pushed into the tree every frame — the widget follows a live value it was given",
        ("heca-grid-ui/",),
    ),
    (
        "live-values-door",
        # Live values have one door, the `heca-reactive` crate; the engine inside it is named there
        # alone, so it can be replaced in one place.
        re.compile(r"\bfloem_reactive\b|\bheca_grid_ui::reactive\b"),
        "live values taken from somewhere other than `heca_reactive` — import them from "
        "`heca_reactive`; the engine inside it is never named outside that crate",
        ("heca-reactive/",),
    ),
    (
        "live-value-trait",
        # A builder of a new type takes `impl IntoLive<T>`; a type gets a line in the one trait's
        # file, never a trait of its own. Matches every `Into…Value` / `IntoMarks`-style trait that
        # hands out a live value, wherever it is declared.
        re.compile(r"\btrait\s+Into\w*(Value|Values)\b|->\s*LiveValue<.*>\s*;"),
        "a trait of its own for a fixed-or-live value — take `impl IntoLive<T>`; a new type gets "
        "one line in the live-value file (`own_value!` or a conversion with why), nothing more",
        ("heca-grid-ui/src/builders/live_value.rs",),
    ),
    (
        "unchecked-measure-name",
        # `measure!` checks the field and then builds the name; calling the builder it expands to
        # skips the check, so a misspelt name would build again.
        re.compile(r"__checked_by_measure_macro"),
        "a theme measure's name made by hand — write `measure!(group.field)`, which the compiler "
        "checks",
        ("heca-theme/src/theme/tokens/mod.rs",),
    ),
    (
        "hidden-by-hand",
        # The library's own machinery (a bound range, the reconciler, the layout pass) moves nodes
        # in and out of the layout itself; a widget says it with a builder.
        re.compile(r"\.set_hidden\s*\("),
        "a part hidden by hand — follow a value with `.hidden(..)` (fixed or live); a slot with "
        "nothing in it is `Flex::empty()`, out of the layout by itself",
        MACHINERY + ("heca-grid-ui/src/reconcile.rs",),
    ),
    (
        "size-by-hand",
        re.compile(
            r"\.(" + SIZE_BUILDERS + r")\(\s*[^)\"]*[\w)\]]\s*[-+*/]\s*[\w(]"
        ),
        "a size computed by hand — sizes are shares and theme steps; the layout engine places "
        "everything",
        MACHINERY + THEME,
    ),
    (
        "pixels-in-template",
        # A track written as text with a pixel in it: a number (`"minmax(12px, auto)"`) or a value
        # put in by `format!` (`"minmax({least}px, auto)"`). Only a string that is a track — it
        # says `fr`, `auto`, `minmax`, `repeat` or `fit-content` — so a message that shows a length
        # (`"a length like \"8px\""`) is not mistaken for one.
        re.compile(
            r"\"(?=[^\"]*(?:\d*fr\b|\bauto\b|\bminmax\(|\brepeat\(|\bfit-content\())"
            r"[^\"]*(\d|\{[\w.:]*\})px\b[^\"]*\""
        ),
        "pixels written into a track template — a track is `auto`, a share (`1fr`) or a theme "
        "step; a part that needs a least size says it with its own `.min_height(..)` / "
        "`.min_width(..)` from the theme",
        MACHINERY + THEME + ("heca-config/",),
    ),
    (
        "children-by-hand",
        # A list of widgets built step by step and then handed over, instead of the children
        # written in the expression, a hidden one `.hidden(..)` from a live value.
        re.compile(
            r"\bVec\s*<\s*(\w+::)*WidgetModel\s*>"
            r"|\.push\(\s*(\w+::)*WidgetModel::(new|from)\s*\("
        ),
        "children assembled by hand — write them in the expression, in order (`.child([a, b, "
        "c])`); one that is not always there is `.hidden(..)` from a live value",
        MACHINERY + ("heca-grid-ui/src/reconcile.rs", "heca-view-realize/src/"),
    ),
    (
        "border-placement",
        # A line placed inside or outside a box by hand: whether a widget's edge is drawn inside its
        # box (a border) or outside it (an outline) is the edge's, decided in one place.
        re.compile(r"\bBorder::(inside|outside)\s*\("),
        "a border placed by hand — a widget paints the edge it declares through `PaintCx::edge` "
        "(its own border or outline), `PaintCx::mark` (a line round a mark inside its box) or "
        "`PaintCx::outlined` (a mark over a box that is not its frame); the door picks the side "
        "and the width",
        ("heca-grid-ui/src/component/paint_cx/", "heca-grid-ui/src/scene/"),
    ),
    (
        "hand-slot",
        # Children put by hand into a part found by its area: where a caller's children go is the
        # widget's content area (HTML `<slot>`), declared once on its base.
        re.compile(r"\.attach\(\s*[a-z_]+\.base_mut\(\)\s*\)"),
        "children attached by hand into one of the widget's parts — name the part once with "
        "`Base::content_area(AREA)` (or `named_content_area(NAME, AREA)`) and let "
        "`Parent::child` / `child_in_slot` put them there; no widget writes a `child` of its own",
        MACHINERY,
    ),
    (
        "removed-name",
        # A name heca removed, written again: old names are removed, never kept, and a caller
        # moves to what replaced it.
        re.compile(
            r"\bChromeConfig\b|\b(left|right)_sidebar_width\(\)|\byield_to_content\b"
            r"|\bWmAction(?:Kind)?\s*::\s*ClearSearch(?:History|Ranking)\b"
            r"|\bhandle_clear_search_(?:history|ranking)\b"
            r"|\bframe_reach\s*:|\.frame_reach\b(?!\s*\()|\bpane_frame_reach\b"
            r"|\btheme\.font_size\b(?!\s*\()|\bset_base_font\b|\bBASE_FONT\b"
            r"|\bgap_ratio\b|\bbadge(_button)?\.font_size\b|\bBase::sized\b|\.sized\(&"
            r"|\b(View)?ScrollAxes\b|\.clone_axes\(\)"
            r"|\bDockFrame::new\([^)]*\)\s*\.leading\(|\bTile::new\(|\bWidgetId::Tile\b"
            r"|\bwidgets::Item\b|\bheca_grid_ui::Item\b|\bWidgetId::Item\b"
            r"|\bwidgets::(Container|container)\b|\bheca_grid_ui::(Container|container)\b"
            r"|\.(fill_slot|slotted|slotted_mut)\(|\bslot_in\("
            r"|\.(offer_to_overlay|deliver_to_overlay|deliver_key|deliver_event)\(|\bfocus(_ov)?\.dispatch\("
            r"|\.(offset_signal|content_extent_signal|viewport_extent_signal|is_on|is_checked)\("
            r"|\.(title_signal|max_lines_signal|wrap_signal|marks_signal|italic_signal"
            r"|underline_signal|strikethrough_signal|text_signal)\(\)"
            r"|(?<![A-Za-z_])Button::empty\(\)"
            r"|\.default_(on|checked|selected|scroll_top)\("
            r"|\bSignalData\b|\bheca_grid_ui::Action\b|\.align_text\(|\.align\(TextAlign::|\bimpl\s+(?:crate::builders::|heca_grid_ui::builders::)?LayoutExt\s+for\b"
            r"|(?<![\w:.])container\(\)(?!\s*->\s*Self\b)|\bContainer::(column|row)\("
            r"|\b(?:View)?Display::(IconOnly|Full|Auto)\b|\bwrap_transparently\b"
            r"|\bBaseFields::transparent\b|\.transparent\b(?!\s*\()"
            r"|\b(?:View)?HintPlacement\b|\.hint_placement\(|\.hint_offset_y\("
        ),
        "a name heca removed — send `clear_search_history` or `clear_search_ranking` by name; "
        "`ChromeConfig` is `AppState::window_size()`; a sidebar's pixel "
        "width (`left_sidebar_width()` / `right_sidebar_width()`, `yield_to_content`) is the "
        "window frame's layout: whether it is on screen is read from the laid-out tree; the pane "
        "layout's `frame_reach` is gone: a pane's frame is its border, inside its box; the theme's "
        "`font_size` field and the base-font thread-local are gone: the UI font is the theme's "
        "root font — `theme.font_size()`, `Theme::with_font_size(f)`; a control's `gap_ratio` is "
        "`gap`, a length (`0.5em`); a badge's `font_size` is gone: its text takes the font of what "
        "holds it; `Base::sized(&BySize)` is `Base::resolve(token)`; `ScrollAxes` is the region's "
        "overflow per axis: `.vertical()` / `.horizontal()` / `.both()` or `overflow_x(..)` / "
        "`overflow_y(..)`; a `DockFrame`'s `leading` part is the caller's own composition in "
        "`.header(..)`, which the variant places like the title; `Tile` is gone: a line of parts is a `Flex::row()` in "
        "the component that shows it; `Item` is gone: a list's row is "
        "`Row::new().variant(RowVariant::List).child(..)`, its parts the row's own children; "
        "`Container` / `container()` were second names for `Flex::column()`: write that; "
        "`fill_slot` / `slotted` / `slot_in` are gone: a widget declares its slot "
        "(`content_area` / `named_content_area` / `single_content_area`) and a caller fills it "
        "with `.child_in_slot(..)`; `FocusManager`'s `dispatch` / `offer_to_overlay` / "
        "`deliver_to_overlay` / `deliver_key` / `deliver_event` are gone: every event goes in "
        "through `heca_grid_ui::dispatch` from the root; a `ScrollBar`'s `offset_signal()` / "
        "`content_extent_signal()` / `viewport_extent_signal()` and a `Toggle`'s `is_on()` / a "
        "`Checkbox`'s `is_checked()` are gone: the caller holds the value — give the widget its "
        "own `Signal` (`.scroll_top(sig)`, `.on(sig)`, `.checked(sig)`, shared both ways) or "
        "hear the user's change with a typed `.on_change(..)`; a `Panel`'s or `Toast`'s "
        "`title_signal()`, a `Toast`'s or `Label`'s `max_lines_signal()`, and a `Label`'s "
        "`wrap_signal()` / `marks_signal()` / `italic_signal()` / `underline_signal()` / "
        "`strikethrough_signal()` are gone: the caller owns the value and passes it to the "
        "builder (`.title(sig)`, `.max_lines(sig)`, `.wrap(sig)`, `.marks(sig)`, `.italic(sig)`, "
        "`.underline(sig)`, `.strikethrough(sig)`), then sets its own signal; "
        "`Button::empty()` is `Button::new()` (no content), and a button that says something is "
        "`Button::from(label)`; the value a user changes is `.value(..)` / `.default_value(..)` on every "
        "widget (`Toggle`, `Checkbox`, `Select`, `Tabs`, `Input`, `ScrollBar`), not `on` / `checked` / "
        "`selected` / `scroll_top`; a `ButtonGroup`'s `.display(Display::..)` is "
        "`.display_mode(DisplayMode::..)`, described `.display_mode(ViewDisplayMode::..)`; "
        "`wrap_transparently` and `BaseFields::transparent` are gone: a wrapper has no box of its "
        "own by `Display::Contents` (`Base::container().contents()`); `HintPlacement` / "
        "`ViewHintPlacement` are `HintPosition` / `ViewHintPosition`, `.hint_placement(..)` is "
        "`.hint_position(..)` and `.hint_offset_y(y)` is `.hint_offset(x, y)`",
        (),
    ),
]

# Rules that hold only in some places: a shared component is pure — it receives values; and a
# component beside a surface does not take the whole app (only the surface's controller, its
# `mod.rs`, reads state).
COMPONENT_RULES = [
    (
        "host-paints-a-widget",
        re.compile(r"(?:\.\s*paint|Component::paint|(?<!\w)paint_(?:child|widget))\s*\("),
        "widget paint draws one node; an application mounts its view with Root.render, and "
        "a native host obtains the whole scene from its window frame",
        lambda path: path.startswith(("heca/src/app/", "heca/src/chrome/window/",
                                      "heca-renderer/examples/showcase/")) or path == "heca/src/lib.rs",
    ),
    (
        "component-reads-state",
        re.compile(r"\b(cx|ctx)\.state\s*\(|\bheca::store\s*\("),
        "a component reading state — it receives values through its properties; only the "
        "surface's controller reads state",
        lambda path: path.startswith("heca/src/components/"),
    ),
    (
        "number-in-const",
        # A size, a glow or a duration given a name is still a number in the code: it belongs to the
        # theme (`[widgets.badge] glow_radius`), where a theme can retune it and no widget repeats it.
        re.compile(
            r"\bconst\s+[A-Z_0-9]+\s*:\s*f(32|64)\s*=\s*(?!-?0[0_]*(\.[0_]*)?\s*;)"
            r"-?\d[\d_]*(\.[\d_]*)?(e-?\d+)?\s*;"
        ),
        "a number hidden in a constant — a widget's measure is a theme value (`metrics().<widget>."
        "<name>`, `widgets.<widget>.<name>` in the theme); a size is a theme step or a share",
        lambda path: path.startswith(UI_CODE),
    ),
    (
        "number-in-paint",
        # A float written in a widget's code is a measure, an intensity, a mix or a duration someone
        # tuned by eye: it belongs to the widget's theme table, where a theme can retune it. Halves,
        # doubles, one, zero and a byte's 255 are arithmetic, not appearance. A named `const` is the
        # rule above's; a tolerance says so with `// syntax-ok:`.
        re.compile(
            r"(?<![\w.])(?!(?:(?:0|1|2|255)\.0+|0\.50*)(?:_?f(?:32|64))?(?![\w.]))\d[\d_]*\.\d[\d_]*(?:e-?\d+)?(?:_?f(?:32|64))?(?![\w.])"
        ),
        "a number tuned by eye in a widget — a measure, an intensity, a mix or a duration is a value "
        "of the widget's theme table (`metrics().<widget>.<name>`); a tolerance says so with "
        "`// syntax-ok: tolerance, not appearance`",
        lambda path: path.startswith("heca-grid-ui/src/widgets/"),
    ),
    (
        "font-scale",
        # A font written as a share of another is a size nobody can retune; a text step is the
        # theme's and follows the user's font. `.font_scale()` with nothing in it reads the size
        # variant's own share, which is the library's.
        re.compile(r"\.font_scale\(\s*[^)\s]"),
        "a font written as a share — name a text step: `.font_size(TextSize::Sm)`",
        lambda path: not path.startswith(MACHINERY),
    ),
    (
        "pixels-by-hand",
        # A measure in pixels given to a builder is the theme's or the user's: a widget names a step
        # or a theme value. A widget writing its own style from what it measured is not a builder
        # call, and the theme, the config chain and the library's machinery build pixels freely.
        re.compile(
            r"\.\w+\(\s*([\w:]+::)?(Token|Space|BorderToken|RadiusToken|TextToken|SizeToken)"
            r"::Px\s*\("
        ),
        "a measure built in pixels — name a step (`Spacing::S2`, `BorderWidth::Thin`) or a theme "
        "value (`Space::theme(measure!(widgets.<w>.<name>))`); pixels are the theme's and the user's",
        lambda path: not path.startswith(MACHINERY + THEME + ("heca-config/",)),
    ),
    (
        "presence-by-hand",
        # A presence moves between trees through `take_presence` / `carry_presence`, which set the
        # open flag to match; a hand swap leaves the flag disagreeing and the widget's open rule then
        # closes, or reopens, what it was handed.
        re.compile(r"\.presence_mut\(\)"),
        "a presence reached by hand — a rebuilt tree takes over the old one's with "
        "`take_presence()` / `carry_presence(..)`; showing or closing a surface is `show()` / "
        "`close()`",
        lambda path: not path.startswith("heca-grid-ui/src/"),
    ),
    (
        "component-takes-the-app",
        re.compile(r"&\s*(mut\s+)?(crate::app_state::)?AppState\b"),
        "a component or a controller taking the whole app — a component receives values, and a "
        "controller reads the states it needs through its context (`cx.state()`), never `AppState`",
        lambda path: path.startswith(UI_SURFACES),
    ),
    (
        "size-from-a-variable",
        # A size given as a bare name or field (`.width(region_w)`, `.gap(self.gap)`): a pixel count
        # carried in from somewhere. A size is written where it is decided — a theme step, a share,
        # `Length::FULL` — or followed (`move || ..`); a name holding a `Length` from the theme says
        # so with `// syntax-ok:`.
        re.compile(
            r"\.(" + SIZE_BUILDERS + r")\(\s*(self\.)?[a-z_][a-z0-9_]*(\.[a-z_][a-z0-9_]*)*\s*\)"
        ),
        "a size carried in a variable — sizes are theme steps, shares or `Length` values from the "
        "theme, written where they are decided; never a pixel count passed along",
        lambda path: path.startswith(UI_CODE),
    ),
]
