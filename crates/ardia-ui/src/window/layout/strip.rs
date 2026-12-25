use super::*;

pub fn strip_rect(width: f32) -> Rect {
    Rect::new(0.0, 0.0, width, tab_strip::CARD_TOP)
}

pub fn strip_peek_rect(frame: PageFrame, width: f32, slide: f32) -> Rect {
    let gap = frame.peek;
    let rest = Rect::new(
        gap.left,
        gap.top,
        (width - 2.0 * gap.left).max(0.0),
        STRIP_PEEK_HEIGHT,
    );
    let shift = (1.0 - ease(slide)) * (rest.h + PEEK_OVERRUN);
    Rect {
        y: rest.y - shift,
        ..rest
    }
}
