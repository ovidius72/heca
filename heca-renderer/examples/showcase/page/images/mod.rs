//! Native and described images use the same loaders, sizing and scene commands.
use super::*;
use heca_grid_ui::image::ImageSource;
use heca_grid_ui::{Image, ImageFit, Svg};
use heca_view::build::Style as _;
use heca_view::{ViewImageFit, build};

#[heca_grid_ui::view]
#[derive(PartialEq)]
pub(super) struct Images {
    theme: Rc<Theme>,
}

impl heca_grid_ui::component::View for Images {
    fn render(&self) -> impl Component {
        let svg = include_str!("../../../../assets/showcase/image.svg");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets/showcase")
            .to_string_lossy()
            .into_owned();
        let described = build::Image::from(heca_view::ViewImageSource::file("image.svg"))
            .asset_root(root.clone())
            .fit(ViewImageFit::Cover)
            .width_pct(1.0)
            .aspect_ratio(1.0)
            .alt("Described SVG, cover");
        let emit: heca_view_realize::IntentEmitter = Rc::new(|_| {});
        let described =
            heca_view_realize::realize(&described, &self.theme, &emit, &mut Default::default())
                .expect("the compiled image fixture must match the library registry");
        Flex::column()
            .gap("2")
            .child(
                Label::new("Image — SVG / PNG / JPEG · shared loader and layout")
                    .font_weight(FontWeight::Bold),
            )
            .child(
                Grid::new()
                    .template_column("1fr 1fr 1fr 1fr")
                    .gap("3")
                    .child(
                        Flex::column()
                            .gap("2")
                            .child(Label::new("Inline SVG · contain"))
                            .child(
                                Svg::from(ImageSource::svg(svg))
                                    .width(Length::FULL)
                                    .aspect_ratio(1.0)
                                    .fit(ImageFit::Contain)
                                    .alt("Inline vector"),
                            ),
                    )
                    .child(
                        Flex::column()
                            .gap("2")
                            .child(Label::new("PNG · cover"))
                            .child(
                                Image::from(ImageSource::file("image.png"))
                                    .asset_root(root.clone())
                                    .width(Length::FULL)
                                    .aspect_ratio(1.0)
                                    .fit(ImageFit::Cover)
                                    .alt("PNG cover"),
                            ),
                    )
                    .child(
                        Flex::column()
                            .gap("2")
                            .child(Label::new("JPEG · stretch"))
                            .child(
                                Image::from(ImageSource::file("image.jpg"))
                                    .asset_root(root)
                                    .width(Length::FULL)
                                    .aspect_ratio(1.0)
                                    .fit(ImageFit::Stretch)
                                    .alt("JPEG stretch"),
                            ),
                    )
                    .child(
                        Flex::column()
                            .gap("2")
                            .child(Label::new("Described SVG · cover"))
                            .child(described),
                    ),
            )
    }
}
