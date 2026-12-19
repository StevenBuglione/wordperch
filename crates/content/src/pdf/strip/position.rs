use std::cmp::Ordering;

use super::{Glyph, GlyphPage};
use crate::java::collections::tim_sort;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Position {
    pub(super) text: String,
    pub(super) dir: f32,
    pub(super) x_dir_adj: f32,
    pub(super) y_dir_adj: f32,
    pub(super) width_dir_adj: f32,
    pub(super) height: f32,
    pub(super) space: f32,
    pub(super) font_size: f32,
    pub(super) font: u32,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) width: f32,
    pub(super) font_pt: i32,
    pub(super) widths: usize,
}

impl Position {
    pub(super) fn new(glyph: &Glyph, page: &GlyphPage) -> Self {
        let [a, b, _, _] = glyph.matrix;
        let length = a.hypot(b);
        let (ux, uy) = if length > 0.0 {
            (a / length, b / length)
        } else {
            (1.0, 0.0)
        };
        let end_x = glyph.x + glyph.advance * ux;
        let end_y = glyph.y + glyph.advance * uy;
        let direction = direction(glyph.matrix);
        let rotation = page.rotation;
        let geometry = Geometry {
            x: glyph.x,
            y: glyph.y,
            end_x,
            end_y,
            width: page.width,
            height: page.height,
        };
        Self {
            text: glyph.text.clone(),
            dir: f32::from(direction),
            x_dir_adj: geometry.x_rot(direction),
            y_dir_adj: geometry.y_adj(direction),
            width_dir_adj: geometry.width_rot(direction),
            height: glyph.height,
            space: glyph.space,
            font_size: glyph.font_size,
            font: glyph.font,
            x: geometry.x_rot(rotation),
            y: geometry.y_adj(rotation),
            width: geometry.width_rot(rotation),
            font_pt: glyph.font_pt,
            widths: 1,
        }
    }
}

pub(super) struct Geometry {
    x: f32,
    y: f32,
    end_x: f32,
    end_y: f32,
    width: f32,
    height: f32,
}

impl Geometry {
    fn x_rot(&self, rotation: u16) -> f32 {
        match rotation {
            0 => self.x,
            90 => self.y,
            180 => self.width - self.x,
            270 => self.height - self.y,
            _ => 0.0,
        }
    }

    fn y_lower_left_rot(&self, rotation: u16) -> f32 {
        match rotation {
            0 => self.y,
            90 => self.width - self.x,
            180 => self.height - self.y,
            270 => self.x,
            _ => 0.0,
        }
    }

    fn y_adj(&self, rotation: u16) -> f32 {
        if rotation == 0 || rotation == 180 {
            self.height - self.y_lower_left_rot(rotation)
        } else {
            self.width - self.y_lower_left_rot(rotation)
        }
    }

    fn width_rot(&self, rotation: u16) -> f32 {
        if rotation == 90 || rotation == 270 {
            (self.end_y - self.y).abs()
        } else {
            (self.end_x - self.x).abs()
        }
    }
}

pub(super) fn direction([a, b, c, d]: [f32; 4]) -> u16 {
    if a > 0.0 && b.abs() < d && c.abs() < a && d > 0.0 {
        0
    } else if a < 0.0 && b.abs() < d.abs() && c.abs() < a.abs() && d < 0.0 {
        180
    } else if a.abs() < c.abs() && b > 0.0 && c < 0.0 && d.abs() < b {
        90
    } else if a.abs() < c && b < 0.0 && c > 0.0 && d.abs() < b.abs() {
        270
    } else {
        0
    }
}

pub(super) fn compare_f32(a: f32, b: f32) -> Ordering {
    a.total_cmp(&b)
}

pub(super) fn compare_positions(p1: &Position, p2: &Position) -> Ordering {
    let by_dir = compare_f32(p1.dir, p2.dir);
    if by_dir != Ordering::Equal {
        return by_dir;
    }
    let (y1, y2) = (p1.y_dir_adj, p2.y_dir_adj);
    let (top1, top2) = (y1 - p1.height, y2 - p2.height);
    let same_line = f64::from((y1 - y2).abs()) < 0.1 || (y2 >= top1 && y2 <= y1) || (y1 >= top2 && y1 <= y2);
    if same_line {
        compare_f32(p1.x_dir_adj, p2.x_dir_adj)
    } else if y1 < y2 {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

pub(super) fn sort_positions(positions: &[Position]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..positions.len()).collect();
    if tim_sort(&mut order, |a, b| compare_at(positions, *a, *b)).is_ok() {
        return order;
    }
    let mut order: Vec<usize> = (0..positions.len()).collect();
    let mut aux = order.clone();
    let mut block = 1;
    while block < order.len() {
        merge_pass(positions, &mut order, &mut aux, block);
        block <<= 1;
    }
    order
}

fn compare_at(positions: &[Position], a: usize, b: usize) -> Ordering {
    match (positions.get(a), positions.get(b)) {
        (Some(p1), Some(p2)) => compare_positions(p1, p2),
        _ => Ordering::Equal,
    }
}

fn merge_pass(positions: &[Position], order: &mut [usize], aux: &mut [usize], block: usize) {
    let n = order.len();
    let mut start = 0;
    while start < n {
        let to = (start + 2 * block).min(n);
        if start + block < n
            && let (Some(run), Some(merged)) = (order.get_mut(start..to), aux.get_mut(start..to))
            && let Some((left, right)) = run.split_at_checked(block)
        {
            merge_runs(positions, left, right, merged);
            run.copy_from_slice(merged);
        }
        start += 2 * block;
    }
}

fn merge_runs(positions: &[Position], left: &[usize], right: &[usize], merged: &mut [usize]) {
    let (mut i, mut j) = (0, 0);
    for slot in merged {
        *slot = match (left.get(i), right.get(j)) {
            (Some(&l), Some(&r)) if compare_at(positions, r, l) == Ordering::Less => {
                j += 1;
                r
            }
            (Some(&l), _) => {
                i += 1;
                l
            }
            (None, Some(&r)) => {
                j += 1;
                r
            }
            (None, None) => break,
        };
    }
}

pub(super) fn contains(outer: &Position, inner: &Position) -> bool {
    let (start, end) = (outer.x_dir_adj, outer.x_dir_adj + outer.width_dir_adj);
    let (other_start, other_end) = (inner.x_dir_adj, inner.x_dir_adj + inner.width_dir_adj);
    if other_end <= start || other_start >= end {
        return false;
    }
    if inner.y_dir_adj + inner.height < outer.y_dir_adj - outer.height
        || inner.y_dir_adj - inner.height > outer.y_dir_adj + outer.height
    {
        return false;
    }
    if other_start > start && other_end < end {
        return true;
    }
    let overlap = end.min(other_end) - start.max(other_start);
    outer.width_dir_adj > 0.0 && overlap / outer.width_dir_adj > 0.15
}

pub(super) fn completely_contains(outer: &Position, inner: &Position) -> bool {
    let (start, end) = (outer.x_dir_adj, outer.x_dir_adj + outer.width_dir_adj);
    let (other_start, other_end) = (inner.x_dir_adj, inner.x_dir_adj + inner.width_dir_adj);
    other_start >= start
        && other_end <= end
        && inner.y_dir_adj <= outer.y_dir_adj
        && inner.y_dir_adj - inner.height >= outer.y_dir_adj - outer.height
}
