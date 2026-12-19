//! Interactive controls and their parts. The parent supplies the remaining groups.

macro_rules! with_controls {
    ($($rest:tt)*) => {
        widget_metrics! {
            /// The measures of the `Button` widget.
            button: ButtonMetrics {
                /// A full hover transition. A step of `[motion]`, or a time with its unit.
                hover_duration: Motion = Motion::Step(Speed::Fast),
                /// Hover glow spread radius — how far the halo reaches (bigger = wider).
                /// Matches the other controls' hover halos (Select/Toggle 16, Checkbox 14);
                /// the previous 30 made a hovered button visibly out of family (user-reported).
                glow_radius: Space = Space::Step(Spacing::S4),
                /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
                /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
                /// 16 px, where `hairline` is 1 px.
                glow: f32 = 1.0,
                /// Hover glow peak intensity — how bright (smaller = thinner/fainter).
                glow_intensity: f32 = 0.12,
                /// REST glow spread radius — deliberately much tighter than the hover halo
                /// so a resting button reads like every other control (Input/Select ≈ 12), not
                /// like a hovered one.
                rest_glow_radius: Space = Space::Step(Spacing::S3),
                /// **This widget's own adaptation of the glow** — a share of `rest_glow_radius`, the step
                /// it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
                /// 12 px, where `hairline` is 1 px.
                rest_glow: f32 = 1.0,
                /// An outline button's hover halo, as a share of its hover glow (`glow_radius` × `glow`).
                outline_glow: f32 = 0.8,
                /// Opacity of the `Secondary` variant's **fill** — a faint `muted` tint. `muted` (a
                /// foreground-family colour that always contrasts the surface and never equals it) instead
                /// of `surface` gives Secondary a consistent "subtly filled" look on every theme: `surface`
                /// sits near `background` on some themes (the fill vanishes) and can even equal `border` on
                /// others (the border vanishes).
                secondary_fill_alpha: f32 = 0.141,
                /// The button's padding, one step per size: a compact button takes a smaller step. All of
                /// it round a button showing only its icon.
                base_padding: BySize<Space> = BySize::each(
                    Space::Step(Spacing::S1),
                    Space::Step(Spacing::S1),
                    Space::Step(Spacing::S2),
                    Space::Step(Spacing::S2_5),
                    Space::Step(Spacing::S1),
                ),
                /// **The left and right padding of a button showing words** — its step plus one character
                /// (`calc(<step> + 1ch)`): the room is there for text, so an icon-only button has none.
                text_padding_x: BySize<Space> = BySize::each(
                    Space::Calc(Calc::add(Term::Step(Spacing::S1), Term::Ch(1.0))),
                    Space::Calc(Calc::add(Term::Step(Spacing::S1), Term::Ch(1.0))),
                    Space::Calc(Calc::add(Term::Step(Spacing::S2), Term::Ch(1.0))),
                    Space::Calc(Calc::add(Term::Step(Spacing::S2_5), Term::Ch(1.0))),
                    Space::Calc(Calc::add(Term::Step(Spacing::S1), Term::Ch(1.0))),
                ),
                /// Gap between composed content items (icon ↔ label …), in `em` of the button's own font, so
                /// the cluster breathes proportionally at every size instead of at a fixed px.
                ///
                /// `0.5em` = **half a character's height**: the text advance is `MONO_ADVANCE_RATIO`
                /// (`0.6`) of the font size, so this is a hair under one character width — the same optical
                /// spacing a space would give between an icon and the word after it, without the pair
                /// drifting apart.
                gap: Space = Space::Em(0.5),
                /// A secondary button's border under the pointer, as a mix from `muted` toward the
                /// foreground.
                secondary_border_mix: f32 = 0.4,
                /// An outline button's fill under the pointer, as an opacity share of the accent.
                outline_fill_alpha: f32 = 0.1,
                /// An outline button's hover halo strength, as a share of `glow_intensity`.
                outline_glow_intensity: f32 = 0.6,
                /// A link's text on press, as a mix from the accent toward the foreground.
                link_flash_mix: f32 = 0.7,
                /// The press flash over a filled button (primary, destructive) — stronger, to read over the
                /// fill.
                filled_flash: f32 = 0.95,
                /// The press flash over any other button.
                flash: f32 = 0.6,
                /// A link's underline — a line step; `underline_share` adapts it.
                underline_width: BorderToken = BorderToken::Step(BorderWidth::Thin),
                /// The underline's share of its step: today's 1.5 px.
                underline_share: f32 = 1.5,
            }
            /// The measures of the `ButtonGroup` widget.
            button_group: ButtonGroupMetrics {
                /// Extra room a button must have before the group takes it back — hysteresis, so the two
                /// thresholds cannot meet and dragging across one width cannot strobe.
                sticky_margin: Space = Space::Step(Spacing::S3),
            }
            /// The measures of the `Checkbox` widget.
            checkbox: CheckboxMetrics {
                /// The box's side, one size per variant.
                box_size: BySize<SizeToken> = BySize::each(
                    SizeToken::Step(Size::S2_5),
                    SizeToken::Step(Size::S2_5),
                    SizeToken::Step(Size::S5),
                    SizeToken::Step(Size::S5),
                    SizeToken::Step(Size::S2),
                ),
                /// Checked indicator size as a fraction of the box at full-on.
                inner_frac: f64 = 0.55,
                /// Indicator corner radius.
                inner_radius: RadiusToken = RadiusToken::Step(Radius::Xs),
                /// Gap between the box and its label.
                label_gap: BySize<Space> = BySize::each(
                    Space::Step(Spacing::S1),
                    Space::Step(Spacing::S1),
                    Space::Step(Spacing::S2),
                    Space::Step(Spacing::S2),
                    Space::Step(Spacing::S1),
                ),
                /// The label's text step, one per size variant — a step below the control's own, as the
                /// check box's words are secondary to its box.
                label_font_size: BySize<TextToken> = BySize::each(
                    TextToken::Step(TextSize::Xs2),
                    TextToken::Step(TextSize::Xs),
                    TextToken::Step(TextSize::Xs),
                    TextToken::Step(TextSize::Sm),
                    TextToken::Step(TextSize::Lg),
                ),
                /// A full check/uncheck pop. A step of `[motion]`, or a time with its unit.
                anim_duration: Motion = Motion::Step(Speed::Fast),
                /// Checked-state glow spread radius.
                glow_radius: Space = Space::Step(Spacing::S4),
                /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
                /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
                /// 14 px, where `lg` is 16 px.
                glow: f32 = 14.0 / 16.0,
                /// Checked-state glow peak intensity.
                glow_intensity: f32 = 0.09,
                /// The press flash.
                flash: f32 = 0.6,
            }
            /// The measures of the `Choice` widget.
            choice: ChoiceMetrics {
                /// An option's inner padding, one step per size: an option in a compact `Select` is tighter
                /// than one in a roomy tab strip without either caller computing pixels.
                base_padding: BySize<Space> = BySize::each(
                    Space::Step(Spacing::S1),
                    Space::Step(Spacing::S1),
                    Space::Step(Spacing::S2),
                    Space::Step(Spacing::S2),
                    Space::Step(Spacing::S1),
                ),
                /// Gap between composed content items (icon ↔ label …), in `em` of the option's own font —
                /// the same half-character rhythm `Button` uses, so an icon+label option and an icon+label
                /// button read identically.
                gap: Space = Space::Em(0.5),
            }
            /// What every control's size variant takes — the text step of its font, one per variant, so a
            /// smaller control takes a smaller step and never a multiple of the base font.
            control: ControlMetrics {
                /// The text step each size variant sets its font to, as a share of the window's base UI
                /// font: caption and small `xs`, normal `sm`, large `base`, header `xl`.
                text: BySize<TextToken> = BySize::each(
                    TextToken::Step(TextSize::Xs),
                    TextToken::Step(TextSize::Xs),
                    TextToken::Step(TextSize::Sm),
                    TextToken::Step(TextSize::Base),
                    TextToken::Step(TextSize::Xl),
                ),
                /// The press flash over a control, as an opacity share of the foreground — what a control
                /// that declares no strength of its own shows when it is used.
                flash: f32 = 0.5,
                /// Opacity of a **disabled** control's content — a button's label, a checkbox's label. It
                /// is drawn in the theme `muted` tone at this reduced alpha so the disabled state reads on
                /// every control, including a transparent Ghost/Link button whose *enabled* rest label is
                /// already `muted` (only the lowered alpha tells them apart).
                disabled_content_alpha: f32 = 0.38,
            }
            /// The measures of the `IconButton` widget.
            icon_button: IconButtonMetrics {
                /// Inset of the icon from the button edge when not pinned to a size, one step per size.
                default_padding: BySize<Space> = BySize::each(
                    Space::Step(Spacing::S1),
                    Space::Step(Spacing::S1),
                    Space::Step(Spacing::S2),
                    Space::Step(Spacing::S2),
                    Space::Step(Spacing::S1),
                ),
                /// A full hover transition. A step of `[motion]`, or a time with its unit.
                hover_duration: Motion = Motion::Step(Speed::Fast),
                /// Hover glow spread + peak intensity (scaled by the theme `glow_size` + hover).
                glow_radius: Space = Space::Step(Spacing::S3),
                /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
                /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
                /// 10 px, where `md` is 12 px.
                glow: f32 = 10.0 / 12.0,
                glow_intensity: f32 = 0.18,
            }
            /// The measures of the `Item` widget.
            item: ItemMetrics {
                /// Width of the left accent bar shown when active.
                active_bar_width: BorderToken = BorderToken::Step(BorderWidth::Thick),
                /// Active left bar height as a fraction of the row (centered, not full height).
                active_bar_frac: f64 = 0.65,
                /// The active bar's halo, as shares of the theme's glow radius and strength.
                glow: f32 = 0.8,
                bar_glow_strength_scale: f32 = 0.3,
                /// Size of the `ActiveMarker::Check` pip.
                check_size: Space = Space::Step(Spacing::S2_5),
                /// **A row's padding above and below**, in `em` of the row's own font — so a caption-size
                /// row (a dock's title) gets less than a normal one, with no table per size.
                padding_y: Space = Space::Em(0.5),
            }
            /// The measures of the `KeyHint` widget.
            key_hint: KeyHintMetrics {
                /// Horizontal / vertical padding inside the keycap, in fractions of the hint font.
                padding_x_frac: f32 = 0.42,
                padding_y_frac: f32 = 0.22,
                /// Per-glyph advance estimate (fraction of font) for sizing the keycap to its text.
                glyph_advance_frac: f32 = 0.62,
                /// Keycap glow intensity (scaled by the theme `glow_size`) — soft, not blazing.
                keycap_glow: f32 = 0.45,
                /// How far a keycap's chip must sit from the theme `background` in luminance for a
                /// background-coloured letter to still read on it. Below this the letter takes the
                /// contrasting tone instead — see `keycap_glyph_color`.
                keycap_min_glyph_contrast: f32 = 0.15,
                /// Keycap font size as a fraction of the wrapped component's resolved font.
                hint_font_mul: f32 = 1.05,
                /// Inset of a `TopCenter` keycap from the target's top edge.
                top_inset: Space = Space::Step(Spacing::S0_5),
                /// Inset of a `CenterRight` keycap from the target's right edge.
                right_inset: Space = Space::Step(Spacing::S1_5),
                /// Keycap font for a **compact** target, as a multiple of the inherited font — smaller, so
                /// the chip stays proportional to the little button it captions.
                hint_compact_mul: f32 = 0.85,
                /// A target no bigger than this on **both** axes cannot hold a cap without hiding its own
                /// content, so the cap goes beside it. In units of the inherited font, so it follows a font
                /// change.
                hint_compact_max_mul: f32 = 2.4,
                /// The air between a compact target and its caption.
                hint_adjacent_gap: Space = Space::Step(Spacing::S0_5),
                /// The band from a large target's top edge that a `HintPlacement::TopLeft` cap is centred
                /// in, in units of the inherited font — roughly one list row, so a tall card gets its
                /// letter on the top line rather than floating in the middle of the picture.
                hint_band_mul: f32 = 2.8,
                /// Inset from a target's left edge, so the cap sits just inside it rather than on its
                /// border.
                left_inset: Space = Space::Step(Spacing::S0_5),
                /// A keycap's halo — a step; `keycap_glow_share` adapts it.
                keycap_glow_radius: Space = Space::Step(Spacing::S2),
                /// The keycap halo's share of its step, at the window's base font: today's 6 px at the
                /// default 15, where `sm` is 8 px.
                keycap_glow_share: f32 = 6.0 / 8.0,
            }
            /// The measures of the `Row` widget.
            row: RowMetrics {
                /// Inset of the active/hover selection pill from the row edges, so its rounded
                /// corners never contend with a rounded container's corners. Small, so the pill keeps a
                /// row's air between its edge and what it marks: in a `Tinted` card (`S1_5`) the text
                /// sits `S1` inside the pill, not against it.
                selection_inset: Space = Space::Step(Spacing::S0_5),
                /// A filled row's rest halo, as a share of the theme's glow radius.
                glow: f32 = 1.0,
                /// Width of the left accent bar shown when active.
                bar_width: BorderToken = BorderToken::Step(BorderWidth::Thick),
                /// The pill cursor's leading bar (`CursorLook::Pill`): its width, where it starts down the
                /// row and how much of the row it spans, and its corners — a menu entry's look, kept as it
                /// was drawn.
                pill_bar_width: BorderToken = BorderToken::Px(2.5),
                pill_bar_from: f64 = 0.2,
                pill_bar_frac: f64 = 0.6,
                pill_bar_radius: RadiusToken = RadiusToken::Step(Radius::Xs),
                /// How far an idle pill-cursor row's text sits from muted towards its own colour.
                pill_idle_text: f32 = 0.75,
                /// Active left bar height as a fraction of the row (centered, not full height).
                bar_frac: f64 = 0.65,
                /// Size of the `ActiveMarker::Check` pip.
                check_size: Space = Space::Step(Spacing::S2_5),
                /// Left gutter the check pip centers in.
                check_gutter: Space = Space::Step(Spacing::S3_5),
                /// The keyboard selection's halo — a step; `selection_glow` adapts it.
                selection_glow_radius: Space = Space::Step(Spacing::S2),
                /// The selection halo's share of its step: today's 8 px, where `sm` is 8 px.
                selection_glow: f32 = 1.0,
                /// The selection halo's strength.
                selection_glow_intensity: f32 = 0.28,
                /// The active bar's halo — a step; `bar_glow` adapts it.
                bar_glow_radius: Space = Space::Step(Spacing::S2),
                /// The bar halo's share of its step: today's 8 px, where `sm` is 8 px.
                bar_glow: f32 = 1.0,
                /// The bar halo's strength.
                bar_glow_intensity: f32 = 0.16,
                /// The selection outline, as a share of the focus line width.
                selection_border_scale: f32 = 1.5,
                /// The selection outline's least width.
                selection_border_floor: BorderToken = BorderToken::Step(BorderWidth::Medium),
            }
            /// The measures of the `ScrollBar` widget.
            scroll_bar: ScrollBarMetrics {
                /// The bar's own width: the track the thumb runs in.
                width: Space = Space::Step(Spacing::S2),
                /// Visible thumb width.
                thumb_width: BorderToken = BorderToken::Step(BorderWidth::Thick),
                /// Offset from the right edge so the thumb sits just inside the pane border.
                thumb_right_inset: Space = Space::Step(Spacing::Px),
                /// Minimum thumb height so long histories stay grabbable.
                min_thumb: Space = Space::Step(Spacing::S6),
                /// Glow intensity at rest.
                glow_rest_intensity: f32 = 0.015,
                /// Glow intensity while hovered/dragging.
                glow_active_intensity: f32 = 0.035,
                /// The thumb's halo — a step; `glow` adapts it.
                glow_radius: Space = Space::Step(Spacing::S3),
                /// The halo's share of its step: today's 10 px, where `md` is 12 px.
                glow: f32 = 10.0 / 12.0,
            }
            /// The measures of the `ScrollRegion` widget.
            scroll_region: ScrollRegionMetrics {
                /// Visible scrollbar thumb width.
                ///
                /// The *visible* thickness only. The space the region reserves beside its content is the
                /// **grab lane** (`THUMB_HIT_W`), which is wider so a slim bar stays easy to hit — so this
                /// is the number to turn to make the bar look thinner, and `THUMB_HIT_W` the one to turn if
                /// it is claiming too much room. The clearance between bar and content is whatever is left
                /// over (11px today).
                scrollbar_width: BorderToken = BorderToken::Step(BorderWidth::Heavy),
                /// Grab lane width: the visible thumb is `SCROLLBAR_W`, but the
                /// click/hover target is this wide (centered on the right edge) so a thin thumb
                /// is still easy to grab — mirrors `MarkerGroup`'s
                /// `GRIP_W` invisible grab padding around its thin bar. Without it the 8px thumb
                /// misses clicks too often.
                thumb_hit_width: Space = Space::Step(Spacing::S4),
                /// Minimum thumb height so a very long list still has a grabbable thumb.
                min_thumb: Space = Space::Step(Spacing::S6),
                /// Wheel step as a fraction of the viewport height per "line" of delta. The
                /// winit wheel delta is already in lines, so one notch (delta ≈ 1) scrolls ~10%
                /// of the viewport — gentle in a small sidebar, scales up for a tall one. (The
                /// previous build multiplied by a fixed line count × font, which made each notch
                /// jump ~75% of a small viewport and overshoot.)
                wheel_step_frac: f64 = 0.1,
                /// How far one **keyboard page** moves, as a fraction of the viewport.
                ///
                /// Not a whole viewport: a sliver of overlap means the line you were reading is still on
                /// screen after the jump, which is what every pager does and what makes paging through a
                /// list readable.
                page_step_frac: f64 = 0.9,
                /// Rest-glow spread radius for a STYLED region (a scrollable panel) — its
                /// share of the theme rest halo; a frameless region has no surface and no glow.
                surface_glow_radius: Space = Space::Step(Spacing::S3),
                /// **This widget's own adaptation of the glow** — a share of `surface_glow_radius`, the
                /// step it is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is
                /// today's 12 px, where `hairline` is 1 px.
                surface_glow: f32 = 1.0,
                /// How long a held track press waits before it starts repeating its paging.
                track_repeat_delay: Motion = Motion::Time(Duration::from_millis(350)),
                /// How long between repeated pages while the track press stays held.
                track_repeat_interval: Motion = Motion::Time(Duration::from_millis(100)),
                /// How long the wheel must be quiet before the gesture counts as finished.
                ///
                /// A wheel reports movement and never reports stopping, so "it ended" can only be inferred
                /// from a pause. Browsers settle `scrollend` the same way and land on roughly this long —
                /// long enough that a slow scroll is one gesture, short enough to feel immediate.
                wheel_idle_end: Motion = Motion::Time(Duration::from_millis(120)),
                /// How quickly a smooth region's view settles where it is going: the time in which it
                /// covers most of the way (a time constant, not a fixed length), so a target that keeps
                /// moving is followed without a stop at each move.
                glide: Motion = Motion::Step(Speed::Fast),
                /// How much of the viewport stays on the content when it is scrolled to an end, as a share.
                keep_in_view: f32 = 0.25,
            }
            /// The measures of the `Select` widget.
            select: SelectMetrics {
                /// Inner horizontal padding of the trigger — the inset of its label. The option rows are
                /// margined so their content lands on this same inset, so the label doesn't jump when the
                /// list opens.
                padding_x: BySize<Space> = BySize::each(
                    Space::Step(Spacing::S1_5),
                    Space::Step(Spacing::S1_5),
                    Space::Step(Spacing::S2_5),
                    Space::Step(Spacing::S3),
                    Space::Step(Spacing::S1),
                ),
                /// Inner vertical padding (trigger).
                padding_y: BySize<Space> = BySize::each(
                    Space::Step(Spacing::S1),
                    Space::Step(Spacing::S1),
                    Space::Step(Spacing::S2),
                    Space::Step(Spacing::S2),
                    Space::Step(Spacing::S1),
                ),
                /// Fallback option-row height as a multiple of the resolved font, used only before the
                /// first layout pass has measured the rows (they are `Choice` children and hug their own
                /// content).
                row_height_ratio: f64 = 2.0,
                /// Padding around the option list inside the panel.
                panel_padding: Space = Space::Step(Spacing::S1),
                /// Gap between the trigger and the panel.
                panel_gap: Space = Space::Step(Spacing::S1),
                glow_radius: Space = Space::Step(Spacing::S4),
                /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
                /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
                /// 16 px, where `hairline` is 1 px.
                glow: f32 = 1.0,
                /// Scrollbar track width — the lane the rows leave clear on their right.
                scrollbar_width: BorderToken = BorderToken::Px(4.0),
                /// Horizontal room reserved for the down-chevron (+ gap).
                chevron_width: BySize<SizeToken> = BySize::each(
                    SizeToken::Step(Size::S2_5),
                    SizeToken::Step(Size::S2_5),
                    SizeToken::Step(Size::S5),
                    SizeToken::Step(Size::S5),
                    SizeToken::Step(Size::S2),
                ),
                /// **The room the rows leave clear on their right** — the trigger's chevron and the open
                /// list's scrollbar lane, together (`calc(chevron_width + scrollbar_width)`): one measure
                /// the rows' padding and the trigger's value slot both read.
                gutter: Space = Space::Calc(Calc::add(
                    Term::Theme(crate::measure!(widgets.select.chevron_width)),
                    Term::Theme(crate::measure!(widgets.select.scrollbar_width)),
                )),
                /// Trigger width when there are no options to hug (a select is sized by its widest option,
                /// and an empty one would otherwise measure to nothing).
                empty_width: BySize<SizeToken> = BySize::each(
                    SizeToken::Step(Size::S14),
                    SizeToken::Step(Size::S14),
                    SizeToken::Step(Size::S28),
                    SizeToken::Step(Size::S28),
                    SizeToken::Step(Size::S12),
                ),
                /// The open list's halo, as a share of the theme's glow radius.
                list_glow: f32 = 1.6,
                /// The list halo's strength, as a share of the theme's glow strength.
                list_glow_strength: f32 = 0.1 / 0.55,
                /// The chevron's width — a size step; `chevron_mark_share` adapts it.
                chevron_mark: SizeToken = SizeToken::Step(Size::S6),
                /// The chevron's share of its step: 9 px, where `icon` is 24 px.
                chevron_mark_share: f32 = 9.0 / 24.0,
                /// Each stroke of the chevron — a line step; `chevron_stroke_share` adapts it.
                chevron_stroke: BorderToken = BorderToken::Step(BorderWidth::Thin),
                /// A stroke's share of its step: today's 1.5 px.
                chevron_stroke_share: f32 = 1.5,
                /// How far each stroke sits below the one above, and how far the chevron sits above the
                /// middle.
                chevron_step: BorderToken = BorderToken::Step(BorderWidth::Medium),
            }
            /// The measures of the `Tabs` widget.
            tabs: TabsMetrics {
                /// Gap between tabs.
                tab_gap: BySize<Space> = BySize::each(
                    Space::Step(Spacing::S0_5),
                    Space::Step(Spacing::S0_5),
                    Space::Step(Spacing::S1_5),
                    Space::Step(Spacing::S1_5),
                    Space::Step(Spacing::S0_5),
                ),
                /// Underline thickness.
                underline_height: BySize<BorderToken> = BySize::each(
                    BorderToken::Step(BorderWidth::Thin),
                    BorderToken::Step(BorderWidth::Thin),
                    BorderToken::Step(BorderWidth::Medium),
                    BorderToken::Step(BorderWidth::Medium),
                    BorderToken::Step(BorderWidth::Thin),
                ),
                /// Gap between a tab's content and its underline. Reserved as a bottom margin on the tabs,
                /// so the strip measures to "the tallest tab + the underline band" without either the
                /// widget or the caller computing a height.
                underline_gap: BySize<BorderToken> = BySize::each(
                    BorderToken::Step(BorderWidth::Thin),
                    BorderToken::Step(BorderWidth::Thin),
                    BorderToken::Step(BorderWidth::Medium),
                    BorderToken::Step(BorderWidth::Medium),
                    BorderToken::Step(BorderWidth::Thin),
                ),
                /// The underline sliding between tabs. A step of `[motion]`, or a time with its unit.
                anim_duration: Motion = Motion::Step(Speed::Fast),
                /// Underline glow radius.
                glow_radius: Space = Space::Step(Spacing::S3),
                /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
                /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
                /// 12 px, where `hairline` is 1 px.
                glow: f32 = 1.0,
                /// Underline glow intensity.
                glow_intensity: f32 = 0.12,
            }
            /// The measures of the `Toggle` widget.
            toggle: ToggleMetrics {
                /// Track width, one size per variant.
                track_width: BySize<SizeToken> = BySize::each(
                    SizeToken::Step(Size::S5),
                    SizeToken::Step(Size::S5),
                    SizeToken::Step(Size::S10),
                    SizeToken::Step(Size::S11),
                    SizeToken::Step(Size::S4),
                ),
                /// Track height, one size per variant; also drives the pill radius.
                track_height: BySize<SizeToken> = BySize::each(
                    SizeToken::Step(Size::S3),
                    SizeToken::Step(Size::S3),
                    SizeToken::Step(Size::S5),
                    SizeToken::Step(Size::S6),
                    SizeToken::Step(Size::S2_5),
                ),
                /// Gap between the knob and the track edge.
                knob_padding: BySize<Space> = BySize::each(
                    Space::Step(Spacing::Px),
                    Space::Step(Spacing::Px),
                    Space::Step(Spacing::S0_5),
                    Space::Step(Spacing::S0_5),
                    Space::Step(Spacing::Px),
                ),
                /// A full off↔on slide. A step of `[motion]`, or a time with its unit.
                anim_duration: Motion = Motion::Step(Speed::Fast),
                /// On-state glow spread radius.
                glow_radius: Space = Space::Step(Spacing::S4),
                /// **This widget's own adaptation of the glow** — a share of `glow_radius`, the step it
                /// is drawn at; the theme's `glow_size` still scales it. Chosen so the glow is today's
                /// 16 px, where `hairline` is 1 px.
                glow: f32 = 1.0,
                /// The knob's own halo, as a share of the toggle's glow (`glow_radius` × `glow`).
                knob_glow: f32 = 0.6,
                /// On-state glow peak intensity.
                glow_intensity: f32 = 0.09,
                /// The press flash.
                flash: f32 = 0.6,
                /// The knob's halo strength, as a share of `glow_intensity`.
                knob_glow_intensity: f32 = 1.5,
            }
            $($rest)*
        }
    };
}
