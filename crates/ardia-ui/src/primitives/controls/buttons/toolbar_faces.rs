use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TileFace {
    pub width: f32,
    pub rest: Hsla,
    pub stroke: Hsla,
}

impl TileFace {
    pub(super) fn frame<E: Styled>(self, element: E) -> E {
        element
            .w(px(self.width))
            .border(px(hairline::PANEL))
            .border_color(self.stroke)
    }
}

impl IconButton {
    pub(crate) fn toolbar_tile_on(
        base: Div,
        id: impl Into<ElementId>,
        height: f32,
        corner: f32,
        open: bool,
        fills: (Hsla, Hsla),
        face: TileFace,
    ) -> Stateful<Div> {
        face.frame(Self::toolbar_surface_on(
            base, id, "", height, corner, open, fills,
        ))
        .when(!open, |this| this.bg(face.rest))
    }

    pub(crate) fn toolbar_chip_on(
        base: Div,
        id: impl Into<ElementId>,
        height: f32,
        titled: bool,
        open: bool,
        fills: (Hsla, Hsla),
    ) -> Stateful<Div> {
        Self::toolbar_surface_on(base, id, "", height, radius::toolbar(), open, fills)
            .w_auto()
            .min_w(px(height))
            .gap(px(TOOLBAR_CHIP_GAP))
            .when(titled, |this| this.px(px(TOOLBAR_CHIP_PADDING)))
    }

    pub(crate) fn toolbar_chip_drop_target(
        chip: Stateful<Div>,
        dropping: bool,
        (fill, ring): (Hsla, Hsla),
    ) -> Stateful<Div> {
        chip.when(dropping, |this| {
            this.bg(fill)
                .border(px(TOOLBAR_DROP_RING))
                .border_color(ring)
        })
    }

    pub(crate) fn tile(mut self, face: TileFace) -> Self {
        self.tile = Some(face);
        self.rest = Some(face.rest);
        self
    }
}
