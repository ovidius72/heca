//! A sidebar's shell: the full-height framed panel a region's docks are mounted in.

use crate::chrome::{Flex, Pane, RegionId, SidebarLook, Spacing, Surface, WidgetModel};
use heca_grid_ui::builders::{
    DragExt as _, IdentityExt as _, LayoutExt as _, Parent as _, PlaceExt as _, PresenceExt as _,
    StyleExt as _,
};

/// Build a sidebar **SHELL** — a full-height, bracket-framed, frosted panel filling a
/// sidebar column. This is **one component, two instances**: the left and right
/// sidebars are the same shell differing only by side and the `content` mounted inside.
///
/// **It asks for `width` and gives it up when the window is too narrow** — CSS
/// `flex: 0 1 <width>; overflow: clip`: in the window frame's middle row the panes cell keeps its
/// least width, and the sidebars shrink, each in proportion to the width it asked for, down to
/// nothing. While `hidden` says so it takes no room and no gap (CSS `display: none`). Both are
/// followed, so a new width or a toggle re-lays the frame out and rebuilds nothing.
///
/// The sidebar is a *shell* that hosts a Provider's content — and that is now literally true:
/// `content` is whatever [`ChromeHost::contributions`] seats in the region (see
/// [`build_region_content`]), so the shell knows nothing about workspaces. A region with no
/// provider mounted passes `None` and renders as an empty frame.
///
/// The body is a [`heca_grid_ui::WidgetModel`](heca_grid_ui::Component) — a provider's render
/// seam returns a built subtree, not a concrete widget type.
pub(in crate::chrome::window) fn build_sidebar_shell(
    region: RegionId,
    width: impl heca_grid_ui::builders::IntoLive<heca_grid_ui::Length>,
    hidden: impl heca_grid_ui::builders::IntoLive<bool>,
    look: &SidebarLook,
    content: Option<WidgetModel>,
) -> Flex {
    // The collapse toggle lives in the always-visible top bar (sidebar-fu-14), so the
    // shell has no header row — the mounted content (if any) fills the body.
    let body = Pane::new()
        .border_style(look.border_style.into())
        // syntax-ok: the sidebar's border width and corner as the user's config sets them (the
        // one place they are decided), handed to the frame unchanged.
        .border_width(look.border_width)
        // syntax-ok: the same — the corner as the user's config sets it.
        .radius(look.border_radius)
        // As tall as the row it is in and as wide as the shell, inside the shell's padding.
        .grow(1.0)
        .padding(Spacing::S3)
        .gap(Spacing::S2)
        .background(look.background)
        // The sidebar's own colour, when it has one; otherwise the frame's default.
        .border_color(look.border_color);
    // **An empty sidebar is still somewhere to put a dock.** Its whole body takes one, named by the
    // region — the name `regions("sidebar.left")` takes — so the drop moves the dock into it
    // (`chrome::dock_drop_action`).
    let place = content.is_none().then(|| {
        Flex::column()
            .grow(1.0)
            .key(region.as_str())
            .accepts([crate::chrome::DOCK_DRAG_KIND])
    });
    // The content is mounted directly: **the shell does not scroll**.
    //
    // Scrolling is per container. Each one nests its own scroll area and scrolls its own content,
    // which is what makes two of them in a sidebar independent. A scroll viewport around the whole
    // stack would defeat that twice over: it takes the wheel for the sidebar instead of the
    // container under the cursor, and — because a viewport measures its content at its natural
    // height, which is the whole point of one — it leaves the containers content-sized, so a
    // fractional share has no height to divide and they bunch at the top.
    //
    // The shell's job is to give containers bounds. It hands them the region's height, they take
    // their shares of it, and each scrolls inside what it got.
    let body = body.child(content).child(place);
    // Air around the panel on its outer side and above and below it. Its side toward the panes has
    // none: the space between a sidebar and the panes is the window row's one gap, the same
    // `[appearance.sidebar] gap`, so it is said once.
    let shell = Surface::column()
        .grow(1.0)
        .background(look.background)
        // syntax-ok: a measure, not a pixel count — the user's sidebar gap as the config hands it
        // out (a `Space`), the one place it is decided.
        .padding(look.gap);
    let shell = match region {
        RegionId::RightSidebar => shell.padding_left(Spacing::S0),
        _ => shell.padding_right(Spacing::S0),
    };
    Flex::column()
        // syntax-ok: a measure, not a pixel count — the width the user set for the sidebar, as
        // the store holds it (a `Length`), followed.
        .width(width)
        // Cut at its edge: like every child of a row it may be narrower than what it holds, and
        // it shows what fits rather than drawing over the panes.
        .overflow(heca_grid_ui::style::Overflow::Clip)
        .hidden(hidden)
        // Named by its region, so where it is on screen is read from the layout.
        .area(region.as_str())
        .child(shell.child(body))
}
