//! Offline DiceBear CC0 1.0 collection artwork generator and GPU texture cache.

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use dicebear_core::{Avatar, Style};
    use egui::{ColorImage, Context, TextureHandle, TextureOptions};
    use serde_json::json;
    use sfxcraft_core::CollectionArtStyle;
    use std::collections::HashMap;

    const AVATAR_PX: u32 = 256;

    fn style_definition(art: CollectionArtStyle) -> &'static str {
        match art {
            CollectionArtStyle::ShapeGrid => dicebear_styles::SHAPE_GRID,
            CollectionArtStyle::Shapes => dicebear_styles::SHAPES,
            CollectionArtStyle::Rings => dicebear_styles::RINGS,
            CollectionArtStyle::Glass => dicebear_styles::GLASS,
            CollectionArtStyle::Waves => dicebear_styles::WAVES,
            CollectionArtStyle::Triangles => dicebear_styles::TRIANGLES,
            CollectionArtStyle::Blobs => dicebear_styles::BLOBS,
            CollectionArtStyle::Constellation => dicebear_styles::CONSTELLATION,
            CollectionArtStyle::Planets => dicebear_styles::PLANETS,
            CollectionArtStyle::Identicon => dicebear_styles::IDENTICON,
            CollectionArtStyle::Marbles => dicebear_styles::MARBLES,
            CollectionArtStyle::Weave => dicebear_styles::WEAVE,
        }
    }

    pub fn render_svg(style: &Style, seed: &str) -> Option<String> {
        let avatar = Avatar::new(
            style,
            json!({
                "seed": seed,
                "size": AVATAR_PX,
                "borderRadius": 0,
            }),
        )
        .ok()?;
        Some(avatar.to_svg().to_string())
    }

    pub fn rasterize_svg(svg: &str) -> Option<ColorImage> {
        egui_extras::image::load_svg_bytes_with_size(
            svg.as_bytes(),
            egui::SizeHint::Size {
                width: AVATAR_PX,
                height: AVATAR_PX,
                maintain_aspect_ratio: true,
            },
            &Default::default(),
        )
        .ok()
    }

    #[derive(Default)]
    pub struct AvatarCache {
        styles: HashMap<CollectionArtStyle, Style>,
        textures: HashMap<(CollectionArtStyle, String), Option<TextureHandle>>,
    }

    impl AvatarCache {
        pub fn get_or_load(
            &mut self,
            ctx: &Context,
            art: CollectionArtStyle,
            seed: &str,
        ) -> Option<TextureHandle> {
            let key = (art, seed.to_string());
            if let Some(cached) = self.textures.get(&key) {
                return cached.clone();
            }

            let style = match self.styles.entry(art) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    let parsed = Style::from_str(style_definition(art)).ok()?;
                    e.insert(parsed)
                }
            };

            let tex = render_svg(style, seed)
                .and_then(|svg| rasterize_svg(&svg))
                .map(|img| {
                    ctx.load_texture(
                        format!("dicebear_{:?}_{}", art, seed),
                        img,
                        TextureOptions::LINEAR,
                    )
                });
            self.textures.insert(key, tex.clone());
            tex
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn all_cc0_collection_styles_generate_and_rasterize() {
            for art in CollectionArtStyle::ALL {
                let style = Style::from_str(style_definition(art))
                    .unwrap_or_else(|e| panic!("failed to parse {:?}: {}", art, e));
                let svg = render_svg(&style, "UI & Menus")
                    .unwrap_or_else(|| panic!("failed to render svg for {:?}", art));
                assert!(svg.contains("<svg"), "{:?} did not produce svg", art);
                let img = rasterize_svg(&svg)
                    .unwrap_or_else(|| panic!("failed to rasterize svg for {:?}", art));
                assert_eq!(img.size, [AVATAR_PX as usize, AVATAR_PX as usize]);
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use egui::{Context, TextureHandle};
    use sfxcraft_core::CollectionArtStyle;

    #[derive(Default)]
    pub struct AvatarCache;

    impl AvatarCache {
        pub fn get_or_load(
            &mut self,
            _ctx: &Context,
            _art: CollectionArtStyle,
            _seed: &str,
        ) -> Option<TextureHandle> {
            None
        }
    }
}

pub use imp::AvatarCache;
