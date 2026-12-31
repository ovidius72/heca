//! How a region divides its height between the containers seated in it.

use super::*;

/// A rule sits between containers, and takes no share of the height.
///
/// It has to be a leaf with its natural height, or it would be handed a share of its own and the
/// containers would each lose height to a 1px line.
#[test]
fn a_rule_separates_containers_without_taking_a_share() {
    use heca_core::layout::Size as CoreSize;
    use heca_grid_ui::LayoutEngine;

    let body = || -> WidgetModel { heca_grid_ui::WidgetModel::new(Flex::column().height(40.0)) };
    let mut stack = Flex::column().gap(8.0).grow(1.0);
    {
        let layout = &mut stack.base_mut().style.layout;
        layout.min_height = Some(Length::Px(0.0));
        layout.flex_shrink = Some(1.0);
    }
    // Two containers with a rule between them, as `build_region_content` assembles them.
    stack.base_mut().children.push(body().flex(1.0));
    stack = stack.child(heca_grid_ui::widgets::Separator::horizontal());
    stack.base_mut().children.push(body().flex(1.0));

    let mut root = Flex::column().height(600.0).child(stack);
    LayoutEngine::new().compute(&mut root, CoreSize::new(300.0, 600.0));

    let kids = &root.base().children[0].base().children;
    assert_eq!(kids.len(), 3, "container, rule, container");
    assert_eq!(
        kids[1].base().style.layout.flex_grow,
        0.0,
        "the rule takes no share"
    );
    assert!(
        kids[1].base().bounds.size.h < 10.0,
        "the rule keeps its own thin height: {:?}",
        kids[1].base().bounds.size.h,
    );
    // Within a pixel: an odd leftover after the rule and the gaps has to land somewhere, so
    // equal shares of an odd number of pixels differ by one. Measured 292 / 1 / 291.
    assert!(
        (kids[0].base().bounds.size.h - kids[2].base().bounds.size.h).abs() <= 1.0,
        "and the containers still share equally around it: {:?}",
        kids.iter()
            .map(|k| k.base().bounds.size.h)
            .collect::<Vec<_>>(),
    );
}

/// Shares divide the region even when the content is taller than it.
///
/// This is the part that looked done and was not. `flex_grow` distributes only *positive* free
/// space, and a container's content is routinely taller than a sidebar — so two containers
/// measured 1214px each inside a 600px body, overflowed the frame, and divided nothing. The fix
/// is a zero base size plus permission to shrink (CSS `flex: 1 1 0`; this vocabulary has no
/// `flex_basis`), which makes the free space the whole region.
///
/// The numbers are asserted rather than the flags, because the flags were "right" while the
/// layout was wrong.
#[test]
fn shares_divide_the_region_even_with_content_taller_than_it() {
    use heca_core::layout::Size as CoreSize;
    use heca_grid_ui::LayoutEngine;

    // A body far shorter than the content it holds, as a sidebar is.
    let tall = || -> WidgetModel {
        let mut inner = Flex::column();
        for _ in 0..20 {
            inner = inner.child(Flex::column().height(60.0));
        }
        heca_grid_ui::WidgetModel::new(heca_grid_ui::ScrollRegion::new().child(inner))
    };

    let mut stack = Flex::column().gap(8.0).grow(1.0);
    {
        let layout = &mut stack.base_mut().style.layout;
        layout.min_height = Some(Length::Px(0.0));
        layout.flex_shrink = Some(1.0);
    }
    for _ in 0..2 {
        stack.base_mut().children.push(tall().flex(1.0));
    }
    let mut body = Flex::column().height(600.0).child(stack);
    LayoutEngine::new().compute(&mut body, CoreSize::new(300.0, 600.0));

    let stack = &body.base().children[0];
    assert!(
        stack.base().bounds.size.h <= 600.0,
        "the stack fits the region instead of overflowing it: {:?}",
        stack.base().bounds.size.h,
    );
    let heights: Vec<f64> = stack
        .base()
        .children
        .iter()
        .map(|c| c.base().bounds.size.h)
        .collect();
    assert_eq!(heights.len(), 2);
    assert!(
        (heights[0] - heights[1]).abs() < 1.0,
        "equal shares are equal: {heights:?}",
    );
    assert!(
        heights[0] > 250.0 && heights[0] < 300.0,
        "each takes about half the 600px region, less the gap: {heights:?}",
    );
}

use crate::chrome::Contribution;
use crate::chrome::{BuildCx, ContainerContribution, RegionSet};
use crate::providers::{ChromeCtx, Provider};

/// A dock whose body is far taller than any part it can be given, as a real dock is — so only the
/// share can explain how a region divides.
struct Sized(
    &'static str,
    Option<f32>,
    Option<heca_grid_ui::order::Order>,
    usize,
);

/// How many 100px rows a dock holds unless a test says otherwise.
const ROWS: usize = 20;

impl Sized {
    /// A dock that says its own part (`.flex(parts)`) and, when given, where it sits.
    fn new(id: &'static str, parts: f32, order: Option<heca_grid_ui::order::Order>) -> Self {
        Self(id, Some(parts), order, ROWS)
    }

    /// A dock that says nothing about its size — the case where the region gives it an equal part.
    fn plain(id: &'static str, rows: usize) -> Self {
        Self(id, None, None, rows)
    }
}

impl Provider for Sized {
    fn id(&self) -> &str {
        self.0
    }
    fn title(&self) -> &str {
        self.0
    }
    fn supported_regions(&self) -> RegionSet {
        RegionSet::sidebars()
    }
    fn build_contribution(&self, _ctx: &ChromeCtx<'_>) -> Contribution {
        let (parts, order, rows) = (self.1, self.2, self.3);
        Contribution::Container(ContainerContribution::new(
            self,
            move |_: &ChromeCtx<'_>, _: &mut BuildCx<'_>| {
                // A body far taller than any part, so only `.flex` can explain the split.
                let mut body = Flex::column();
                if let Some(parts) = parts {
                    body = body.flex(parts);
                }
                if let Some(order) = order {
                    body = body.order(order);
                }
                for _ in 0..rows {
                    body = body.child(Flex::column().height(100.0));
                }
                body
            },
        ))
    }
}

/// **A dock that says nothing about its size still gets an equal part, and keeps to it.**
///
/// Two docks neither declaring a `.flex`, holding very different amounts: twelve rows of 100px
/// (twice the whole 600px region) and three. Laid out through the real wrappers the host puts round
/// every dock (header, pick letter, focus scope), they come out equal and inside the region. Left
/// to their content they would not: the bigger would take most of the room. This is what the
/// wrappers used to be told by hand — a dock that held more than its part kept its content height
/// and pushed its neighbour out — now said once, by the wrapper.
#[test]
fn docks_that_say_nothing_split_the_region_equally_whatever_they_hold() {
    use heca_grid_ui::{LayoutEngine, Size};

    let chrome = SharedChromeState::new(
        heca_grid_ui::Length::Px(280.0),
        heca_grid_ui::Length::Px(260.0),
    );
    let mut host = super::ChromeHost::new(chrome.events());
    host.register(
        super::RegionId::LeftSidebar,
        Box::new(Sized::plain("first", 12)),
    );
    host.register(
        super::RegionId::LeftSidebar,
        Box::new(Sized::plain("second", 3)),
    );
    let theme = GuiTheme::default();
    let emit = ChromeIntentEmitter::of(
        crate::app::interaction::InteractionSource::Keyboard,
        |_, _| {},
    );
    let catalog = crate::actions::ActionCatalog::with_builtins();
    let ctx = ChromeCtx::for_build(&chrome, &theme, &emit, &catalog);
    let body = super::build_region_content(
        &host,
        super::RegionId::LeftSidebar,
        &ctx,
        &mut super::ChromeSignals::default(),
        &mut super::DragItemRegistry::default(),
    )
    .expect("two docks are seated, so the region has a body");

    let mut region: heca_grid_ui::WidgetModel =
        heca_grid_ui::WidgetModel::new(Flex::column().width(200.0).height(600.0).child(body));
    LayoutEngine::new().compute(region.as_mut(), Size::new(200.0, 600.0));

    // The column holds [first, rule, second]; the rule is a sibling and asks for no part.
    let column = &region.base().children[0];
    let heights: Vec<f64> = column
        .base()
        .children
        .iter()
        .map(|c| c.base().bounds.size.h)
        .collect();
    assert_eq!(heights.len(), 3, "two docks and a rule: {heights:?}");
    let (first, second) = (heights[0], heights[2]);
    assert!(
        (first - second).abs() < 1.0,
        "equal parts, whatever each holds: {heights:?}"
    );
    assert!(
        first > 250.0 && first < 320.0,
        "each takes about half the 600px region, not what it holds: {heights:?}"
    );
    let bottom = column.base().children[2].base().bounds;
    assert!(
        bottom.loc.y + bottom.size.h <= 601.0,
        "neither dock pushes the other out of the region: {heights:?}"
    );
}

/// **A share written in place resizes the dock with nothing rebuilt** — what a drag of the edge
/// between two docks does on every step: it writes each dock's share where the dock's box is, and
/// the next layout lays the region out at those shares.
#[test]
fn a_share_written_in_place_resizes_the_dock_with_nothing_rebuilt() {
    use heca_grid_ui::{LayoutEngine, Size};

    let chrome = SharedChromeState::new(
        heca_grid_ui::Length::Px(280.0),
        heca_grid_ui::Length::Px(260.0),
    );
    let mut host = super::ChromeHost::new(chrome.events());
    for id in ["first", "second"] {
        host.register(super::RegionId::LeftSidebar, Box::new(Sized::plain(id, 3)));
    }
    let theme = GuiTheme::default();
    let emit = ChromeIntentEmitter::of(
        crate::app::interaction::InteractionSource::Keyboard,
        |_, _| {},
    );
    let catalog = crate::actions::ActionCatalog::with_builtins();
    let ctx = ChromeCtx::for_build(&chrome, &theme, &emit, &catalog);
    let body = super::build_region_content(
        &host,
        super::RegionId::LeftSidebar,
        &ctx,
        &mut super::ChromeSignals::default(),
        &mut super::DragItemRegistry::default(),
    )
    .expect("two docks are seated");
    let mut region: heca_grid_ui::WidgetModel =
        heca_grid_ui::WidgetModel::new(Flex::column().width(200.0).height(600.0).child(body));
    let mut engine = LayoutEngine::new();
    engine.compute(region.as_mut(), Size::new(200.0, 600.0));

    for (id, share) in [("first", 3.0), ("second", 1.0)] {
        crate::chrome::dock_box_mut(region.as_mut(), id)
            .expect("the dock's box")
            .set_flex(share);
    }
    engine.compute(region.as_mut(), Size::new(200.0, 600.0));
    let mut height = |id| {
        crate::chrome::dock_box_mut(region.as_mut(), id)
            .expect("the dock's box")
            .base()
            .bounds
            .size
            .h
    };
    let (first, second) = (height("first"), height("second"));
    assert!(
        (first / second - 3.0).abs() < 0.1,
        "3 : 1, laid out at once: {first} / {second}"
    );
}

/// **A dock says its own size, on the body it builds, and the region honours it.**
///
/// Two docks in one sidebar, one built with `.flex(3.0)` and one with `.flex(1.0)` — the line a
/// plugin author writes. Laid out in a real 400px region they split 3:1, whatever each holds. No
/// template on the region and no method on the provider: a region is a list anyone may append
/// to, so sizes written there break when one more dock arrives.
#[test]
fn a_dock_says_its_own_size_and_the_region_honours_it() {
    use heca_grid_ui::{LayoutEngine, Size};

    let chrome = SharedChromeState::new(
        heca_grid_ui::Length::Px(280.0),
        heca_grid_ui::Length::Px(260.0),
    );
    let mut host = super::ChromeHost::new(chrome.events());
    host.register(
        super::RegionId::LeftSidebar,
        Box::new(Sized::new("big", 3.0, None)),
    );
    host.register(
        super::RegionId::LeftSidebar,
        Box::new(Sized::new("small", 1.0, None)),
    );
    let theme = GuiTheme::default();
    let emit = ChromeIntentEmitter::of(
        crate::app::interaction::InteractionSource::Keyboard,
        |_, _| {},
    );
    let catalog = crate::actions::ActionCatalog::with_builtins();
    let ctx = ChromeCtx::for_build(&chrome, &theme, &emit, &catalog);
    let body = super::build_region_content(
        &host,
        super::RegionId::LeftSidebar,
        &ctx,
        &mut super::ChromeSignals::default(),
        &mut super::DragItemRegistry::default(),
    )
    .expect("two docks are seated, so the region has a body");

    let mut region: heca_grid_ui::WidgetModel =
        heca_grid_ui::WidgetModel::new(Flex::column().width(200.0).height(400.0).child(body));
    LayoutEngine::new().compute(region.as_mut(), Size::new(200.0, 400.0));

    // The column holds [big, rule, small]; the rule is a sibling and asks for no part.
    let column = &region.base().children[0];
    let heights: Vec<f64> = column
        .base()
        .children
        .iter()
        .map(|c| c.base().bounds.size.h)
        .collect();
    println!("big / rule / small: {heights:?}");
    assert_eq!(
        heights.len(),
        3,
        "two docks and one rule between them: {heights:?}"
    );
    let (big, small) = (heights[0], heights[2]);
    assert!(
        (big / small - 3.0).abs() < 0.05,
        "the docks split 3:1 as each asked, whatever they hold: {heights:?}",
    );
    let bottom = column.base().children[2].base().bounds;
    assert!(
        bottom.loc.y + bottom.size.h <= 401.0,
        "neither dock pushes the other out of the region: {heights:?}",
    );

    // **And where it sits, said the same way**: the dock added second asks for `.order(-1)` and
    // comes first, with the rule still between the two rather than above both.
    let mut host = super::ChromeHost::new(chrome.events());
    host.register(
        super::RegionId::LeftSidebar,
        Box::new(Sized::new("big", 3.0, None)),
    );
    host.register(
        super::RegionId::LeftSidebar,
        Box::new(Sized::new("small", 1.0, Some((-1).into()))),
    );
    let body = super::build_region_content(
        &host,
        super::RegionId::LeftSidebar,
        &ctx,
        &mut super::ChromeSignals::default(),
        &mut super::DragItemRegistry::default(),
    )
    .expect("two docks are seated");
    let mut region: heca_grid_ui::WidgetModel =
        heca_grid_ui::WidgetModel::new(Flex::column().width(200.0).height(400.0).child(body));
    LayoutEngine::new().compute(region.as_mut(), Size::new(200.0, 400.0));
    let heights: Vec<f64> = region.base().children[0]
        .base()
        .children
        .iter()
        .map(|c| c.base().bounds.size.h)
        .collect();
    println!("ordered small / gap / big: {heights:?}");
    // The space between two docks is a widget of its own (a dock dropped there lands after the
    // one above), holding the 1px rule.
    let rule = region.base().children[0].base().children[1].base().children[0]
        .base()
        .bounds
        .size
        .h;
    assert!(
        heights[0] < heights[2] && rule <= 2.0,
        "the small dock comes first and the rule sits between: {heights:?}, rule {rule}",
    );

    // **And whoever ADDS a dock can say both, over what its body says** — the line for placing
    // a dock you did not write. `big` asked for 3 parts on its body; its placer says 1 and puts
    // it last; `small` asked for 1 and first, and its placer says 3.
    use crate::chrome::{PlaceDock, regions};
    let mut host = super::ChromeHost::new(chrome.events());
    regions("sidebar.left").append([
        Sized::new("big", 3.0, None).flex(1.0).order(1),
        Sized::new("small", 1.0, Some((-1).into()))
            .flex(3.0)
            .order(0),
    ]);
    host.mount_pending(&[]);
    let body = super::build_region_content(
        &host,
        super::RegionId::LeftSidebar,
        &ctx,
        &mut super::ChromeSignals::default(),
        &mut super::DragItemRegistry::default(),
    )
    .expect("two docks are seated");
    let mut region: heca_grid_ui::WidgetModel =
        heca_grid_ui::WidgetModel::new(Flex::column().width(200.0).height(400.0).child(body));
    LayoutEngine::new().compute(region.as_mut(), Size::new(200.0, 400.0));
    let heights: Vec<f64> = region.base().children[0]
        .base()
        .children
        .iter()
        .map(|c| c.base().bounds.size.h)
        .collect();
    println!("placed small(3) / rule / big(1): {heights:?}");
    assert!(
        (heights[0] / heights[2] - 3.0).abs() < 0.05,
        "the placer's parts and order win over the bodies': {heights:?}",
    );
}

/// Wrapping a container in the focus ring + pick keycap must not disturb the shares.
///
/// The wrappers are transparent, so the share has to be applied to the **outermost** node: on the
/// body it would leave the wrapper content-sized, and two containers would divide nothing —
/// exactly the failure once measured (1214px each inside a 600px body). Pixels are
/// asserted, not flags, because the flags were right while the layout was broken.
#[test]
fn the_focus_wrappers_do_not_disturb_the_shares() {
    use heca_core::layout::Size as CoreSize;
    use heca_grid_ui::LayoutEngine;
    use heca_grid_ui::widgets::{FocusScope, KeyHint};

    // A body far taller than the region it is given, as a real dock is.
    let tall = || -> WidgetModel {
        let mut inner = Flex::column();
        for _ in 0..20 {
            inner = inner.child(Flex::column().height(60.0));
        }
        heca_grid_ui::WidgetModel::new(heca_grid_ui::ScrollRegion::new().grow(1.0).child(inner))
    };
    // The wrapping `focus_and_pick` applies, without needing a render context for it; the share
    // is the body's, the box the wrappers stand for.
    let wrapped = || -> WidgetModel {
        heca_grid_ui::WidgetModel::new(
            FocusScope::new().child(KeyHint::new().child(tall().flex(1.0))),
        )
    };

    let mut stack = Flex::column().gap(8.0).grow(1.0);
    {
        let layout = &mut stack.base_mut().style.layout;
        layout.min_height = Some(Length::Px(0.0));
        layout.flex_shrink = Some(1.0);
    }
    for _ in 0..2 {
        stack.base_mut().children.push(wrapped());
    }
    let mut body = Flex::column().height(600.0).child(stack);
    LayoutEngine::new().compute(&mut body, CoreSize::new(300.0, 600.0));

    let stack = &body.base().children[0];
    let heights: Vec<f64> = stack
        .base()
        .children
        .iter()
        .map(|c| c.base().bounds.size.h)
        .collect();
    assert_eq!(heights.len(), 2);
    assert!(
        (heights[0] - heights[1]).abs() < 1.0,
        "equal shares are still equal through the wrappers: {heights:?}",
    );
    assert!(
        heights[0] > 250.0 && heights[0] < 300.0,
        "each still takes about half the 600px region, less the gap: {heights:?}",
    );
    // And the wrappers pass the height straight down — a ring around a box half the size of the
    // box would be worse than no ring.
    let ring = &stack.base().children[0];
    let hinted = &ring.base().children[0];
    let dock = &hinted.base().children[0];
    assert_eq!(
        (ring.base().bounds.size.h, dock.base().bounds.size.h),
        (heights[0], heights[0]),
        "ring, keycap wrapper and dock all measure the same box",
    );
}

/// A container that asked for **no** share keeps its content height through the wrappers.
///
/// `grow = 0.0` means "size me to my content", and a zero base size inside a content-sized parent
/// would collapse the whole thing to nothing — which is why the pass-down is conditional.
#[test]
fn a_content_sized_container_keeps_its_height_through_the_wrappers() {
    use heca_core::layout::Size as CoreSize;
    use heca_grid_ui::LayoutEngine;
    use heca_grid_ui::widgets::{FocusScope, KeyHint};

    let body: WidgetModel = heca_grid_ui::WidgetModel::new(Flex::column().height(120.0).flex(0.0));
    // What `focus_and_pick` does with `share = 0.0`: wrap, and touch no layout.
    let wrapped: WidgetModel =
        heca_grid_ui::WidgetModel::new(FocusScope::new().child(KeyHint::new().child(body)));
    let mut region = Flex::column().height(600.0).child(wrapped);
    LayoutEngine::new().compute(&mut region, CoreSize::new(300.0, 600.0));

    let ring = &region.base().children[0];
    assert_eq!(
        ring.base().bounds.size.h,
        120.0,
        "content-sized means the content's height, not zero and not the region's",
    );
}

/// **A placement is lettered by its own mount id** — `workspaces` and `workspaces.2` are two
/// targets, not one. Asserted through the door every target now uses rather than a host-side
/// projection helper, which is what this replaced.
#[test]
fn a_second_placement_of_a_container_is_its_own_letter_target() {
    let mode = crate::app_state::InputMode::DockPick {
        candidates: vec![
            ('a', "workspaces".to_string()),
            ('b', "workspaces.2".to_string()),
        ],
    };
    let wanted = crate::chrome::hint::wanted_for_tests(&mode);
    assert_eq!(
        wanted,
        vec![
            (
                crate::chrome::hint::Offer::ByKey("workspaces".to_string()),
                'a',
            ),
            (
                crate::chrome::hint::Offer::ByKey("workspaces.2".to_string()),
                'b',
            ),
        ],
    );
}

/// **A dock is carried by the window's move key and lands beside another**. Every seat says
/// it is a dock and takes docks beside it; the space between two docks takes one too, named after
/// the dock above; an empty sidebar takes one, named by the region.
#[test]
fn docks_are_carried_by_the_move_key_and_land_beside_each_other() {
    use crate::providers::ChromeCtx;
    let chrome = SharedChromeState::new(
        heca_grid_ui::Length::Px(280.0),
        heca_grid_ui::Length::Px(260.0),
    );
    let mut host = super::ChromeHost::new(chrome.events());
    for id in ["first", "second"] {
        host.register(
            super::RegionId::LeftSidebar,
            Box::new(crate::providers::WorkspacesContainerProvider::new(id)),
        );
    }
    let theme = GuiTheme::default();
    let emit = ChromeIntentEmitter::of(
        crate::app::interaction::InteractionSource::Keyboard,
        |_, _| {},
    );
    let catalog = crate::actions::ActionCatalog::with_builtins();
    let ctx = ChromeCtx::for_build(&chrome, &theme, &emit, &catalog)
        .with_move_key(heca_config::theme::ModifierKey::Alt);
    let mut drag = super::DragItemRegistry::default();
    let body = super::build_region_content(
        &host,
        super::RegionId::LeftSidebar,
        &ctx,
        &mut super::ChromeSignals::default(),
        &mut drag,
    )
    .expect("two docks are seated");

    let [first, gap, second] = &body.base().children[..] else {
        panic!("two docks and the space between them");
    };
    for seat in [first, second] {
        let b = seat.base();
        assert_eq!(b.drag_kind.as_deref(), Some(crate::chrome::DOCK_DRAG_KIND));
        assert!(seat.accepts_drag(Some(crate::chrome::DOCK_DRAG_KIND)));
        let gate = b
            .drag_gate
            .as_ref()
            .expect("carried only while the move key is held");
        assert!(gate(heca_grid_ui::Modifiers {
            alt: true,
            ..Default::default()
        }));
        assert!(
            !gate(heca_grid_ui::Modifiers::default()),
            "a plain press is the rows'"
        );
    }
    assert_eq!(
        drag.get("first"),
        Some(&super::ChromeDragItem::Dock("first".into()))
    );
    let gap_key = gap
        .base()
        .key
        .clone()
        .expect("the space between docks is named");
    assert!(gap.accepts_drag(Some(crate::chrome::DOCK_DRAG_KIND)));
    assert_eq!(
        drag.get(&gap_key),
        Some(&super::ChromeDragItem::DockGap {
            after: "first".into()
        }),
        "a dock dropped between lands after the one above",
    );

    let empty = super::build_sidebar_shell(
        super::RegionId::RightSidebar,
        heca_grid_ui::Length::Px(280.0),
        false,
        &super::SidebarLook {
            background: heca_grid_ui::Color::TRANSPARENT,
            gap: heca_grid_ui::style::Space::Px(8.0),
            border_style: heca_config::appearance::BorderStyle::Bordered,
            border_width: 1.0,
            border_radius: 12.0,
            border_color: None,
        },
        None,
    );
    fn find_key<'a>(
        c: &'a dyn heca_grid_ui::Component,
        key: &str,
    ) -> Option<&'a dyn heca_grid_ui::Component> {
        if c.base().key.as_deref() == Some(key) {
            return Some(c);
        }
        c.base()
            .children
            .iter()
            .find_map(|ch| find_key(ch.as_ref(), key))
    }
    let place =
        find_key(&empty, "sidebar.right").expect("an empty sidebar is somewhere to put a dock");
    assert!(place.accepts_drag(Some(crate::chrome::DOCK_DRAG_KIND)));
}

/// **Every dock has a header** — its grip picks the dock up with no key, alone in its region too —
/// and a dock folded to its header takes no share, its body hidden.
#[test]
fn docks_sharing_a_region_have_headers_and_fold() {
    use crate::providers::ChromeCtx;
    let chrome = SharedChromeState::new(
        heca_grid_ui::Length::Px(280.0),
        heca_grid_ui::Length::Px(260.0),
    );
    let mut host = super::ChromeHost::new(chrome.events());
    for id in ["first", "second"] {
        host.register(
            super::RegionId::LeftSidebar,
            Box::new(crate::providers::WorkspacesContainerProvider::new(id)),
        );
    }
    chrome.set_container_collapsed("second", true);
    let theme = GuiTheme::default();
    let emit = ChromeIntentEmitter::of(
        crate::app::interaction::InteractionSource::Keyboard,
        |_, _| {},
    );
    let catalog = crate::actions::ActionCatalog::with_builtins();
    let ctx = ChromeCtx::for_build(&chrome, &theme, &emit, &catalog);
    let body = super::build_region_content(
        &host,
        super::RegionId::LeftSidebar,
        &ctx,
        &mut super::ChromeSignals::default(),
        &mut super::DragItemRegistry::default(),
    )
    .expect("two docks are seated");
    let [first, _gap, second] = &body.base().children[..] else {
        panic!("two docks and the space between them");
    };
    fn has_handle(c: &dyn heca_grid_ui::Component) -> bool {
        c.base().drag_handle || c.base().children.iter().any(|ch| has_handle(ch.as_ref()))
    }
    for seat in [first, second] {
        assert!(
            seat.base().drag_by_handle.get_untracked(),
            "a headed dock is picked up by its grip"
        );
        assert!(
            has_handle(seat.as_ref()),
            "and its header carries that grip"
        );
    }
    // The share is the dock's box's: the column inside the wrappers that have none.
    let share = |seat: &WidgetModel| {
        let mut dock = seat.as_ref();
        while dock.base().is_contents() {
            dock = dock.base().children[0].as_ref();
        }
        dock.base().style.layout.flex
    };
    assert_eq!(share(second), Some(0.0), "folded: no share");
    // The cursor standing on a header lights it, as it lights any row of the dock.
    assert!(
        heca_grid_ui::select_key_in_scope(
            first.as_ref(),
            "first",
            Some(&crate::chrome::dock_header_key("first"))
        ),
        "the header is a row the dock's cursor lights"
    );
    assert!(share(first).is_some_and(|f| f > 0.0), "open: its share");

    // One dock alone in its region still has its header.
    let mut alone = super::ChromeHost::new(chrome.events());
    alone.register(
        super::RegionId::LeftSidebar,
        Box::new(crate::providers::WorkspacesContainerProvider::new("only")),
    );
    let body = super::build_region_content(
        &alone,
        super::RegionId::LeftSidebar,
        &ctx,
        &mut super::ChromeSignals::default(),
        &mut super::DragItemRegistry::default(),
    )
    .expect("one dock");
    assert!(
        heca_grid_ui::node_with_key(body.as_ref(), "only")
            .expect("the dock")
            .base()
            .drag_by_handle
            .get_untracked(),
        "alone too, it has its header, and its grip carries it"
    );
}
