//! **Reading a finished scene**: the stretches the host flushes one at a time, the draws that
//! left a box, and the overlays in the order they stack.

use super::{DrawCommand, HostCmd, HostDraw, Scene};
use heca_core::layout::Rectangle;

impl Scene {
    /// **The base layer cut at every piece of host work**, so a host can do each in scene order:
    /// flush a run, do the work where the scene put it, flush the next run over it. The work is a
    /// terminal surface to draw or a backdrop to blur — a blur takes exactly what the runs before it
    /// drew, and nothing after.
    ///
    /// Each run is **self-contained**: the clips open at a cut are closed at the end of the run and
    /// re-opened at the start of the next, so a run flushed on its own is clipped exactly as it was
    /// in place. The outline band stays last, so a frame drawn over its children lands over the
    /// surface too. A scene with no host work is one run, equal to
    /// [`base_layer`](Scene::base_layer).
    pub fn base_runs(&self) -> Vec<BaseRun> {
        let mut runs = Vec::new();
        let mut open: Vec<Rectangle> = Vec::new();
        let mut draws = Scene::new();
        for cmd in self.commands.iter().chain(self.outline.iter()) {
            match cmd {
                DrawCommand::Host(HostCmd {
                    draw,
                    rect,
                    alpha,
                    echo,
                    rounded,
                }) => {
                    for _ in &open {
                        draws.commands.push(DrawCommand::PopClip);
                    }
                    let clip = open.iter().copied().reduce(|a, b| {
                        a.intersection(b).unwrap_or(Rectangle::new(
                            a.loc,
                            heca_core::layout::Size::new(0.0, 0.0),
                        ))
                    });
                    let work = match draw.clone() {
                        HostDraw::Image { image, fit, color } => HostWork::Image(ImageAt {
                            image,
                            fit,
                            color,
                            rect: *rect,
                            alpha: *alpha,
                            clip,
                            rounded: *rounded,
                        }),
                        HostDraw::Surface { id } => HostWork::Surface(SurfaceAt {
                            id,
                            rect: *rect,
                            alpha: *alpha,
                            clip,
                            echo: *echo,
                            rounded: *rounded,
                        }),
                        HostDraw::Backdrop { radius, corner } => HostWork::Backdrop(BackdropAt {
                            radius,
                            corner,
                            rect: *rect,
                            alpha: *alpha,
                            clip,
                        }),
                    };
                    runs.push(BaseRun {
                        draws: std::mem::take(&mut draws),
                        then: Some(work),
                    });
                    for rect in &open {
                        draws.commands.push(DrawCommand::PushClip(*rect));
                    }
                }
                DrawCommand::PushClip(r) => {
                    open.push(*r);
                    draws.commands.push(cmd.clone());
                }
                DrawCommand::PopClip => {
                    open.pop();
                    draws.commands.push(cmd.clone());
                }
                _ => draws.commands.push(cmd.clone()),
            }
        }
        runs.push(BaseRun { draws, then: None });
        runs
    }

    /// **What this scene draws outside `within`** — the framework's own answer to "does anything
    /// paint past the box it was given?", so a sweep asks it instead of re-implementing the walk.
    ///
    /// Two crates asked it, each with its own copy of the clip arithmetic, and both copies carried
    /// the same defect: a clip that lies **entirely outside** the clip already open has an empty
    /// intersection, and treating that as "no clip at all" reports every draw inside it as an
    /// escape. It is the opposite — nothing inside such a clip reaches the screen at all. That
    /// alone accounted for five phantom escapes in the catalog sweep, which is why it was
    /// committed `#[ignore]`d.
    ///
    /// **Base layer only, by design.** The overlay band exists precisely for what must leave its
    /// box — a dropdown opened inside a scroll region, a hint keycap on a half-visible row — so
    /// asking this of it would forbid the feature.
    ///
    /// Rects and text runs only: those carry the widget's picture. A zero-sized draw is skipped —
    /// a box squeezed to nothing paints nothing, wherever its origin ended up.
    pub fn draws_outside(&self, within: Rectangle) -> Vec<Escape> {
        let mut out = Vec::new();
        // `None` = an empty clip: everything inside it is scissored away.
        let mut clips: Vec<Option<Rectangle>> = Vec::new();
        for cmd in self.commands.iter().chain(self.outline.iter()) {
            let (what, rect) = match cmd {
                DrawCommand::PushClip(r) => {
                    let inner = match clips.last() {
                        Some(Some(open)) => open.intersection(*r),
                        Some(None) => None,
                        None => Some(*r),
                    };
                    clips.push(inner);
                    continue;
                }
                DrawCommand::PopClip => {
                    clips.pop();
                    continue;
                }
                DrawCommand::Text(t) if t.text.is_empty() => continue,
                DrawCommand::Text(t) => (format!("text {:?}", t.text), t.rect),
                DrawCommand::Rect(r) => ("rect".to_string(), r.rect),
                _ => continue,
            };
            if rect.size.w <= 0.0 || rect.size.h <= 0.0 {
                continue;
            }
            let visible = match clips.last() {
                Some(Some(clip)) => clip.intersection(rect),
                Some(None) => None,
                None => Some(rect),
            };
            let Some(rect) = visible else { continue };
            if rect.loc.x < within.loc.x - 0.5
                || rect.loc.x + rect.size.w > within.loc.x + within.size.w + 0.5
            {
                out.push(Escape { what, rect });
            }
        }
        out
    }

    /// **How far a frame drawn in this scene reaches outside `within`**, in logical pixels — the
    /// widest band of any border, corner bracket or line past `within`'s edges, on the base layer
    /// with the clips in force (what a clip cuts never reaches the screen). A border drawn inside
    /// its rect reaches nowhere past it; an outline, drawn outside, reaches out by its width: what
    /// a widget's [`Outline`](crate::Outline) answers as its reach. Glows are not frames and are
    /// not counted; nor is a draw nobody can see (a transparent colour or no width).
    pub fn frame_overhang(&self, within: Rectangle) -> f64 {
        let grow = |r: Rectangle, by: f64| {
            Rectangle::new(
                crate::Point::new(r.loc.x - by, r.loc.y - by),
                crate::Size::new(r.size.w + 2.0 * by, r.size.h + 2.0 * by),
            )
        };
        let mut clips: Vec<Option<Rectangle>> = Vec::new();
        let mut reach: f64 = 0.0;
        for cmd in self.commands.iter().chain(self.outline.iter()) {
            let band = match cmd {
                DrawCommand::PushClip(r) => {
                    let inner = match clips.last() {
                        Some(Some(open)) => open.intersection(*r),
                        Some(None) => None,
                        None => Some(*r),
                    };
                    clips.push(inner);
                    continue;
                }
                DrawCommand::PopClip => {
                    clips.pop();
                    continue;
                }
                DrawCommand::Rect(r) => match r.border {
                    // A border inside its rect (`box-sizing: border-box`) reaches nowhere past it.
                    Some(b) if b.width > 0.0 && b.color.a > 0 => match b.placement {
                        super::BorderPlacement::Inside => r.rect,
                        super::BorderPlacement::Outside => grow(r.rect, f64::from(b.width)),
                    },
                    _ => continue,
                },
                DrawCommand::Brackets(b) if b.thickness > 0.0 && b.color.a > 0 => {
                    grow(b.rect, f64::from(b.thickness))
                }
                DrawCommand::Line(l) if l.width > 0.0 && l.color.a > 0 => {
                    let (x0, x1) = (l.start.x.min(l.end.x), l.start.x.max(l.end.x));
                    let (y0, y1) = (l.start.y.min(l.end.y), l.start.y.max(l.end.y));
                    grow(
                        Rectangle::new(
                            crate::Point::new(x0, y0),
                            crate::Size::new(x1 - x0, y1 - y0),
                        ),
                        f64::from(l.width) / 2.0,
                    )
                }
                _ => continue,
            };
            let visible = match clips.last() {
                Some(Some(clip)) => clip.intersection(band),
                Some(None) => None,
                None => Some(band),
            };
            let Some(band) = visible else { continue };
            reach = reach
                .max(within.loc.x - band.loc.x)
                .max(within.loc.y - band.loc.y)
                .max(band.loc.x + band.size.w - (within.loc.x + within.size.w))
                .max(band.loc.y + band.size.h - (within.loc.y + within.size.h));
        }
        reach
    }

    /// One sub-scene per overlay, in paint (z) order, each holding that overlay's
    /// commands in the base slot so a host renders it as a single rects→text pass.
    /// Segments are yielded **depth-first ascending** (stable within a depth):
    /// top-level overlays in record order, then nested ones — so an overlay opened
    /// *inside* another overlay's paint (a `Select` dropdown inside a `Dialog`)
    /// composites **above** everything its parent draws after it (the parent's
    /// later action buttons), not just above what came before. Within one depth,
    /// flushing in record order makes each overlay occlude the ones below it — a
    /// later overlay's panel paints over an earlier overlay's text — which fixes
    /// the overlapping-overlay text bleed a single flattened
    /// [`overlay_layer`](Scene::overlay_layer) pass produces.
    pub fn overlay_segments(&self) -> impl Iterator<Item = Scene> + '_ {
        let mut order: Vec<&(usize, usize, usize)> = self.overlay_segs.iter().collect();
        order.sort_by_key(|&&(_, _, depth)| depth); // stable: record order within a depth
        order.into_iter().map(|&(start, end, _)| Scene {
            commands: self.overlay[start..end].to_vec(),
            ..Default::default()
        })
    }
}

/// One stretch of a scene's base layer, and the host work the scene puts after it — see
/// [`Scene::base_runs`].
#[derive(Debug, Clone)]
pub struct BaseRun {
    /// What to flush first: ordinary rects and text, clipped as they were in the scene.
    pub draws: Scene,
    /// The work that goes over `draws`, or `None` for the last run.
    pub then: Option<HostWork>,
}

impl BaseRun {
    /// The terminal surface this run ends with, if it ends with one.
    pub fn surface(&self) -> Option<SurfaceAt> {
        match &self.then {
            Some(HostWork::Surface(at)) => Some(*at),
            _ => None,
        }
    }
}

/// What the host does between two runs.
#[derive(Debug, Clone, PartialEq)]
pub enum HostWork {
    /// Rasterise and composite a reusable vector asset here.
    Image(ImageAt),
    /// Draw a terminal surface here.
    Surface(SurfaceAt),
    /// Blur what the runs before drew, here.
    Backdrop(BackdropAt),
}

/// Where the scene put a backdrop: how far to blur, its box, its opacity and what clips it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BackdropAt {
    /// The blur radius, in logical pixels.
    pub radius: f32,
    /// How round the blurred box is, in logical pixels.
    pub corner: f32,
    pub rect: Rectangle,
    pub alpha: f32,
    /// Every clip open where the backdrop was recorded, intersected — `None` when nothing clips it.
    pub clip: Option<Rectangle>,
}

/// Where the scene put a surface: the opaque id the widget gave it, its box, its opacity and what
/// clips it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceAt {
    pub id: u64,
    pub rect: Rectangle,
    pub alpha: f32,
    /// Every clip open where the surface was recorded, intersected — `None` when nothing clips it.
    /// An empty intersection is a zero-sized rect: nothing of it shows.
    pub clip: Option<Rectangle>,
    /// A picture of the surface rather than the surface's own place — see
    /// [`HostCmd::echo`](crate::scene::HostCmd::echo).
    pub echo: bool,
    /// The round corners it is cut to, on top of `clip` — see
    /// [`Rounded`](crate::scene::Rounded).
    pub rounded: Option<crate::scene::Rounded>,
}

/// One draw that fell outside the box it was measured against — see
/// [`Scene::draws_outside`](Scene::draws_outside). Carries **what** was drawn, not just where, so a
/// failing sweep names the content that escaped instead of an anonymous rectangle.
#[derive(Debug, Clone, PartialEq)]
pub struct Escape {
    /// The draw, described the way a reader can find it: `text "item 04"`, or `rect`.
    pub what: String,
    /// Where it landed, already intersected with the clips in force.
    pub rect: Rectangle,
}

impl std::fmt::Display for Escape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} spans {:.0}..{:.0}",
            self.what,
            self.rect.loc.x,
            self.rect.loc.x + self.rect.size.w,
        )
    }
}

/// A vector asset placed by the scene, with the same clipping and opacity as other content.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageAt {
    pub image: std::sync::Arc<crate::image::ImageData>,
    pub fit: crate::image::ImageFit,
    pub color: crate::Color,
    pub rect: Rectangle,
    pub alpha: f32,
    pub clip: Option<Rectangle>,
    pub rounded: Option<super::Rounded>,
}
