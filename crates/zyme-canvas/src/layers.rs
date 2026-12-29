//! LAYERS' rows, as `@zyme/workspace.slint`'s `ZLayers` shows them: Z's, and
//! Impress's since [556]. `layers_glue!` puts them on a window's `layers`.

use slint::Image;
use zyme_format::Blend;

use crate::piece::Piece;
use crate::{effects, thumb};

/// The blend modes, in the order of the panel's buttons.
pub const BLENDS: [Blend; 5] = [Blend::Normal, Blend::Multiply, Blend::Screen, Blend::Darken, Blend::Lighten];

pub fn blend_name(blend: Blend) -> &'static str {
    match blend {
        Blend::Normal => "normal",
        Blend::Multiply => "multiply",
        Blend::Screen => "screen",
        Blend::Darken => "darken",
        Blend::Lighten => "lighten",
    }
}

/// A layer's row: `@zyme/workspace.slint`'s `LayerRow`, which each window
/// generates its own of.
#[derive(Debug, Clone)]
pub struct Row {
    pub name: String,
    pub blend: &'static str,
    pub current: bool,
    pub selected: bool,
    pub visible: bool,
    pub thumb: Image,
    pub has_mask: bool,
    pub mask_thumb: Image,
    pub mask_on: bool,
    pub on_mask: bool,
    pub twin: bool,
    pub adjusted: bool,
    pub adjustment: i32,
}

/// Every layer's row, top first (layers are bottom first).
pub fn rows(piece: &Piece) -> Vec<Row> {
    piece
        .doc
        .layers
        .iter()
        .enumerate()
        .rev()
        .map(|(index, layer)| {
            let current = piece.current() == Some(index);
            // An adjustment layer's mask covers the canvas, and it has no
            // pixels: its row shows a glyph and the mask ([140]).
            let bounds = if layer.is_adjustment() { piece.size() } else { layer.pixels().dimensions() };
            let mask_thumb = layer.mask.as_ref().map(|mask| thumb::mask(mask, bounds)).unwrap_or_default();
            Row {
                name: layer.props.name.clone(),
                blend: blend_name(layer.props.blend),
                current,
                selected: piece.is_selected(index),
                visible: layer.props.visible,
                thumb: if layer.is_adjustment() {
                    mask_thumb.clone()
                } else {
                    thumb::pixels(layer.pixels(), layer.props.adjust)
                },
                has_mask: layer.mask.is_some(),
                mask_thumb,
                mask_on: layer.mask.as_ref().is_some_and(|mask| mask.enabled),
                on_mask: current && piece.on_mask(),
                twin: piece.twin(index).is_some(),
                adjusted: !layer.props.adjust.is_none(),
                adjustment: effects::kind(layer.effect),
            }
        })
        .collect()
}
