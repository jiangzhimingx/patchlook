use gpui::{Bounds, ListOffset, ListState, Pixels, Point, Size, point, px, size};
use gpui_base::ScrollbarHandle;
use std::{ops::Range, rc::Rc};

use super::{DiffFile, DiffLinePosition, DiffSide, state::DisplayRow};

/// A contiguous group of changes in the diff's current row layout.
pub struct DiffOverviewMark {
    pub rows: Range<usize>,
    pub target: DiffLinePosition,
    pub removed: bool,
    pub added: bool,
}

/// A scrollbar handle whose units are the diff's projected rows. Its marks,
/// scroll offset and visible extent use the same scale, including folded rows.
#[derive(Clone)]
pub struct DiffOverview {
    pub(crate) list: ListState,
    pub(crate) row_height: Pixels,
    pub(crate) marks: Rc<[DiffOverviewMark]>,
}

impl DiffOverview {
    pub fn marks(&self) -> &[DiffOverviewMark] {
        &self.marks
    }

    pub fn row_count(&self) -> usize {
        self.list.item_count()
    }

    pub fn scroll_by(&self, distance: Pixels) {
        self.list.scroll_by(distance);
    }

    fn height_at(&self, index: usize) -> Pixels {
        self.list
            .bounds_for_item(index)
            .map_or(self.row_height, |bounds| bounds.size.height)
            .max(px(1.))
    }

    fn first_visible_row(&self) -> f32 {
        let top = self.list.logical_scroll_top();
        top.item_ix as f32 + (top.offset_in_item / self.height_at(top.item_ix)).clamp(0., 1.)
    }

    fn visible_rows(&self) -> f32 {
        let first = self.first_visible_row();
        let bottom = self.list.viewport_bounds().bottom();
        let mut end = first;
        for index in self.list.logical_scroll_top().item_ix..self.row_count() {
            let Some(bounds) = self.list.bounds_for_item(index) else {
                break;
            };
            if bounds.top() >= bottom {
                break;
            }
            end = index as f32
                + if bounds.bottom() <= bottom {
                    1.
                } else {
                    (bottom - bounds.top()) / bounds.size.height
                };
        }
        (end - first).max(0.)
    }
}

impl ScrollbarHandle for DiffOverview {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.list.viewport_bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        point(px(0.), -px(self.first_visible_row()))
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        let row = f32::from(-offset.y).max(0.);
        if row > 0. && row + self.visible_rows() >= self.row_count() as f32 - 0.001 {
            self.list.scroll_to_end();
            return;
        }
        let index = row as usize;
        self.list.scroll_to(ListOffset {
            item_ix: index,
            offset_in_item: self.height_at(index) * row.fract(),
        });
    }

    fn content_size(&self) -> Size<Pixels> {
        size(
            self.viewport_bounds().size.width,
            px(self.row_count() as f32),
        )
    }

    fn scroll_viewport_size(&self) -> Option<Size<Pixels>> {
        Some(size(
            self.viewport_bounds().size.width,
            px(self.visible_rows()),
        ))
    }

    fn start_drag(&self) {
        self.list.scrollbar_drag_started();
    }

    fn end_drag(&self) {
        self.list.scrollbar_drag_ended();
    }
}

pub(crate) fn marks_for_rows(rows: &[DisplayRow], files: &[DiffFile]) -> Rc<[DiffOverviewMark]> {
    let mut marks: Vec<DiffOverviewMark> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let DisplayRow::Code {
            file,
            original,
            modified,
            changed: true,
            ..
        } = row
        else {
            continue;
        };
        if let Some(last) = marks
            .last_mut()
            .filter(|last| last.rows.end == index && rows[index - 1].file() == *file)
        {
            last.rows.end += 1;
            last.removed |= original.is_some();
            last.added |= modified.is_some();
            continue;
        }
        let (side, line) = match (original, modified) {
            (Some(line), _) => (DiffSide::Original, *line),
            (None, Some(line)) => (DiffSide::Modified, *line),
            (None, None) => continue,
        };
        let document = &files[*file];
        marks.push(DiffOverviewMark {
            rows: index..index + 1,
            target: DiffLinePosition::new(
                document.path().clone(),
                side,
                document.line_number(side, line),
            ),
            removed: original.is_some(),
            added: modified.is_some(),
        });
    }
    marks.into()
}
