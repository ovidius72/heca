use super::*;

impl GpuState {
    pub(crate) fn render(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(0.05);
        self.last_frame = now;

        // Zoom-aware scale: a bigger effective scale shrinks the logical viewport, so
        // the same widgets render larger (a global zoom). Feed it to both renderers
        // for crisp rasterization at the zoomed size.
        let phys = self.window.inner_size();
        let eff = self.effective_scale();
        self.grid.set_scale_factor(eff);
        self.text.set_scale_factor(eff);
        let scale = eff as f32;
        let (w, h) = (phys.width as f32 / scale, phys.height as f32 / scale);

        self.grid.set_screen_size(&self.queue, w, h);
        self.text.set_screen_size(&self.queue, w, h);

        // Theme switching: when the theme selection changes, load the new theme
        // and rebuild the showcase tree so every widget picks up the new palette.
        let theme_idx = self.ctl.theme_idx.get_untracked();
        if theme_idx != self.current_theme_idx {
            let restore_scroll = (self.scroll.0.get_untracked(), self.scroll.1.get_untracked());
            self.current_theme_idx = theme_idx;
            self.theme = load_grid_theme(THEME_NAMES[theme_idx]);
            // Reset control signals to match the new theme's baked-in values.
            self.ctl.glow.set(self.theme.colors.glow_size);
            self.ctl.radius.set(self.theme.border_radius());
            self.ctl.border.set(self.theme.border_width());
            self.ctl.font.set(self.theme.font_size());
            self.ctl.intensity.set(self.theme.colors.intensity);
            self.ctl.overlay_frame.set(self.theme.colors.overlay_frame);

            let built = build_ui(&self.theme, self.ctl);
            let BuiltUi {
                ui,
                scroll,
                sidebar_mode,
                rail_hints,
                rail_states,
                rail_letters,
                attention,
                palette_open,
                menu_open,
                menu_anchor,
                toasts,
            } = built;
            self.ui = ui;
            self.ui.restore = Some(restore_scroll);
            self.scroll = scroll;
            self.sidebar_mode = sidebar_mode;
            self.rail_hints = rail_hints;
            self.rail_states = rail_states;
            self.rail_letters = rail_letters;
            self.attention = attention;
            self.palette_open = palette_open;
            self.menu_open = menu_open;
            self.menu_anchor = menu_anchor;
            self.toasts = toasts;
            self.focus.clear(self.ui.root.tree_mut());
            self.force_full = true;
            self.window
                .set_title(&format!("{} — {}", APP_TITLE, self.theme.colors.name));
        }

        // Fold live theme controls in (paint-only except font, which reflows layout).
        self.theme.colors.glow_size = self.ctl.glow.get_untracked();
        self.theme.colors.border_radius = self.ctl.radius.get_untracked().into();
        self.theme.colors.border_width = self.ctl.border.get_untracked().into();
        self.theme.colors.intensity = self.ctl.intensity.get_untracked();
        self.theme.colors.overlay_frame = self.ctl.overlay_frame.get_untracked();
        let font = self.ctl.font.get_untracked();
        if (font - self.theme.font_size()).abs() > f32::EPSILON {
            self.theme = std::mem::take(&mut self.theme).with_font_size(font);
        }
        // Global ZOOM control: the effective scale changed the logical viewport, so
        // relayout against the new (w, h).
        let zoom = self.ctl.zoom.get_untracked();
        if (zoom - self.applied_zoom).abs() > f32::EPSILON {
            self.applied_zoom = zoom;
        }

        self.ui.root.set_theme(&self.theme);
        let mut scene = self.ui.frame(Size::new(w.into(), h.into()), dt);
        self.force_full |= self.ui.root.was_measured();
        let animating = self.ui.root.is_animating();
        decorate_scene(&mut scene, &self.theme, w, h, self.clip_demo);

        // Damage region for this frame: full on an input/layout/scroll change (it can
        // alter unknown regions), otherwise just the widgets that flagged themselves
        // needs-paint (a spinner, the caret) — so an animation repaints only its rect.
        // `collect_damage` also clears the flags. Union damage across BOTH trees.
        let dirty = heca_grid_ui::collect_damage(self.ui.root.tree());
        self.force_full |= self.ui_images.ready_since_last_frame();
        self.ui_images.begin_frame();
        let damage: Option<[f32; 4]> = if std::mem::take(&mut self.force_full) {
            None // whole frame
        } else {
            match dirty {
                Some(r) => Some([
                    r.loc.x as f32,
                    r.loc.y as f32,
                    r.size.w as f32,
                    r.size.h as f32,
                ]),
                // Animated but reported no damage (an un-wired continuous animation)
                // → repaint in full for correctness; nothing dirty → empty rect
                // (render nothing; the blit shows the preserved scene texture).
                None if animating => None,
                None => Some([0.0, 0.0, 0.0, 0.0]),
            }
        };
        heca_renderer::set_frame_damage(damage, scale, [phys.width, phys.height]);

        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            _ => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("showcase"),
            });
        self.compositor
            .clear_scene(&mut encoder, damage, scale, self.theme.colors.background);

        // Render the UI into the compositor's persistent scene texture (not directly
        // to the swapchain), then blit it to screen. The persistent texture is what
        // makes damage-region redraw possible — unchanged pixels survive between
        // frames, so a frame can re-render only the damaged region.
        let scene_view = self.compositor.scene_view();

        // Each pass is a rects-then-text flush (the renderer draws all queued rects,
        // then all queued text). Base first, then each overlay as its *own* pass — so
        // overlay content occludes base text (not just base rects), AND a later overlay
        // occludes an earlier one. Flushing every overlay in a single pass would draw
        // all overlay rects then all overlay text, letting a lower overlay's text bleed
        // over a higher overlay's panel (the overlapping-overlay text-bleed bug).
        // Reset the renderers' per-frame buffer offsets so the base + overlay passes
        // append to the persistent buffers (no per-frame staging allocation).
        self.grid.begin_frame();
        self.text.begin_frame();
        let glow_alpha_scale = heca_renderer::scene::glow_alpha_scale_for_background(
            self.theme.colors.background.to_f32x4(),
        );
        for layer in std::iter::once(scene.base_layer()).chain(scene.overlay_segments()) {
            for run in layer.base_runs() {
                enqueue_scene(&mut self.grid, &mut self.text, &run.draws, glow_alpha_scale);
                self.grid.render(&self.queue, scene_view, &mut encoder);
                self.text
                    .render(&self.queue, scene_view, &mut encoder, None);
                if let Some(heca_grid_ui::HostWork::Image(at)) = run.then {
                    self.ui_images.draw(
                        heca_renderer::ui_image::ImageFrame {
                            device: &self.device,
                            queue: &self.queue,
                            encoder: &mut encoder,
                            target: scene_view,
                            stencil: at.rounded.map(|_| self.compositor.stencil_view()),
                            viewport: (self.config.width as f32, self.config.height as f32),
                            scale,
                        },
                        &at,
                    );
                }
            }
        }
        // Blit the composited scene onto the swapchain.
        self.compositor.blit(&view, &mut encoder);
        self.queue.submit(std::iter::once(encoder.finish()));
        self.queue.present(frame);

        // Decide when the next frame is needed: a continuous animation (spinner,
        // slide) runs at the ~30fps cap; otherwise sleep until the soonest timed
        // redraw a widget asks for (e.g. a focused caret's next blink) — or, if
        // nothing is pending, wait for input. This keeps a focused idle Input from
        // pegging a core at the full frame rate just to blink twice a second.
        self.next_frame_in = self.ui.root.next_redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebuilding_the_theme_preserves_the_readers_scroll_position() {
        let mut theme = Theme::default();
        let ctl = ThemeCtl {
            glow: signal(theme.colors.glow_size),
            radius: signal(theme.border_radius()),
            border: signal(theme.border_width()),
            font: signal(theme.font_size()),
            intensity: signal(theme.colors.intensity),
            overlay_frame: signal(theme.colors.overlay_frame),
            size: signal(WidgetSize::Normal),
            zoom: signal(ZOOM_DEFAULT),
            theme_idx: signal(0),
        };
        let viewport = Size::new(600.0, 700.0);
        let mut built = build_ui(&theme, ctl);
        built.ui.frame(viewport, 0.0);
        for y in [0.0, 900.0, 2400.0] {
            let position = (
                built.ui.root.tree_mut().scroll_to_x(50.0),
                built.ui.root.tree_mut().scroll_to(y),
            );
            let font = theme.font_size() + 1.0;
            theme = theme.with_font_size(font);
            let mut replacement = build_ui(&theme, ctl);
            replacement.ui.restore = Some(position);
            replacement.ui.frame(viewport, 0.0);
            assert_eq!(
                (
                    replacement.scroll.0.get_untracked(),
                    replacement.scroll.1.get_untracked()
                ),
                position,
                "theme rebuilding must not jump to a preselected catalog example"
            );
            built = replacement;
        }
    }
}

#[cfg(test)]
mod palette_keys {
    use super::*;
    use heca_grid_ui::{GridKey, Handled, KeyPress, Keymap};

    /// **The open command palette answers its keys** — the arrows move its selection and Escape
    /// closes it, delivered the one way the library delivers a key (`dispatch` from the root).
    /// They are the palette's, around the field that holds its focus, so they reach it by bubbling.
    #[test]
    fn the_open_command_palette_answers_its_keys() {
        let theme = Theme::default();
        let ctl = ThemeCtl {
            glow: signal(theme.colors.glow_size),
            radius: signal(theme.border_radius()),
            border: signal(theme.border_width()),
            font: signal(theme.font_size()),
            intensity: signal(theme.colors.intensity),
            overlay_frame: signal(theme.colors.overlay_frame),
            size: signal(WidgetSize::Normal),
            zoom: signal(ZOOM_DEFAULT),
            theme_idx: signal(0),
        };
        let mut built = build_ui(&theme, ctl);
        built.palette_open.set(true);
        for _ in 0..3 {
            built.ui.frame(
                Size::new(900.0, 420.0),
                heca_grid_ui::testing::FRAME_SECONDS,
            );
        }
        let keymap = Keymap::with_defaults();
        let mut press = |key| {
            let press = KeyPress {
                key,
                text: None,
                mods: Default::default(),
            };
            keymap.deliver_press(&press, |ev| built.ui.root.handle(ev))
        };
        assert_eq!(
            press(GridKey::ArrowDown),
            Handled::Yes,
            "the arrow moves the selection"
        );
        assert_eq!(
            press(GridKey::Escape),
            Handled::Yes,
            "Escape is the palette's"
        );
        let _ = built.ui.root.advance(heca_grid_ui::testing::FRAME_SECONDS);
        assert!(!built.palette_open.get_untracked(), "and it closes it");
    }
}
