//! What a section view and an auxiliary view draw on their parent view, on its paper (#13046,
//! #13044), so a reader can find where each looks from:
//!
//! - A section view's **cutting line**: a narrow chain line along the line's points, wide at its ends
//!   and where it turns, with an arrow at each end pointing the way the section looks and the
//!   section's letter beyond each arrow (ISO 128-44's cutting plane, `A–A`).
//! - An auxiliary view's **viewing arrow**: an arrow outside the parent pointing at it the way the
//!   auxiliary view looks, with the view's letter beyond its tail.
//!
//! Everything here is in the parent's paper millimetres, centred on the parent as its lines are, and
//! the same size at any scale until a drafting profile gives these sizes.

use solidcore_record::{Seg2, Vec2};
use solidcraft_doc::drawing::cutting_line::{ArrowSide, SectionKind};
use solidcraft_geom::Aabb2;
use solidcraft_geom::paper::annotate::Leader;
use solidcraft_geom::paper::line::{LineGroup, LineKind};
use solidcraft_geom::paper::{Item, MAX_COORDINATE_MM};
use solidcraft_geom::prelude::*;

use crate::drawing_dimension_paper::{ARROW, GAP_MM};

/// How long the wide piece at each end of a cutting line is, and the wide piece across each of its
/// turns, on paper.
pub(super) const WIDE_MM: f64 = 6.0;
/// How long a section's or an auxiliary view's arrow is, tail to tip, on paper: its arrowhead is a
/// dimension's.
pub(super) const ARROW_MM: f64 = 8.0;
/// How far outside its parent's boundary an auxiliary view's arrow stops.
pub(super) const OUTSIDE_MM: f64 = 4.0;

/// A cutting line on its parent's paper: its strokes and arrows, and where the middle of its letter
/// goes at each end (first, last).
#[derive(Debug, PartialEq)]
pub(super) struct CuttingMarks {
    pub items: Vec<Item>,
    pub letters: [Vec2; 2],
}

/// The cutting line through `points` (paper millimetres, two or more, none two in a row the same) of
/// `kind`, its arrows on `arrows`' side walking from the first point, so pointing `looks` (a unit
/// square to the first segment) across the first and last segments, or square to the last segment on
/// the same side for an aligned line, whose arms differ. Its letter is `half` in size each way.
/// None when the points don't make a line on paper.
pub(super) fn cutting_line(points: &[Vec2], kind: SectionKind, arrows: ArrowSide, looks: Vec2, half: Vec2, group: LineGroup) -> Option<CuttingMarks> {
    let on_paper = |p: &Vec2| p.is_finite() && p.x.abs() <= MAX_COORDINATE_MM && p.y.abs() <= MAX_COORDINATE_MM;
    if points.len() < 2 || !points.iter().all(on_paper) || points.windows(2).any(|w| w[0].dist(w[1]) <= 0.0) {
        return None;
    }
    let (&first, &last) = (points.first()?, points.last()?);
    let (narrow, wide) = (LineKind::Thin.width_mm(group), LineKind::Visible.width_mm(group));
    let path: Vec<Seg2> = points.windows(2).map(|w| Seg2::Line { a: w[0], b: w[1] }).collect();
    let length = path.iter().map(Seg2::length).sum();
    let mut items = vec![Item::Stroke { path, closed: false, width_mm: narrow, pattern: Some(crate::drawing_view::chain_line(1, group, length)) }];
    // The wide pieces: from each end along its segment, and across each turn along both legs; none
    // longer than half its segment, so two never overlap.
    let wide_piece = |from: Vec2, to: Vec2, mm: f64| {
        let towards = (to - from).normalized().unwrap_or(Vec2::X);
        Seg2::Line { a: from, b: from + towards * mm.min(from.dist(to) / 2.0) }
    };
    let stroke = |path: Vec<Seg2>| Item::Stroke { path, closed: false, width_mm: wide, pattern: None };
    let n = points.len();
    items.push(stroke(vec![wide_piece(first, points[1], WIDE_MM)]));
    items.push(stroke(vec![wide_piece(last, points[n - 2], WIDE_MM)]));
    for w in points.windows(3) {
        let (before, corner, after) = (w[0], w[1], w[2]);
        let (back, on) = (wide_piece(corner, before, WIDE_MM / 2.0), wide_piece(corner, after, WIDE_MM / 2.0));
        // As one path through the corner, so the wide line turns it.
        items.push(stroke(vec![Seg2::Line { a: back.end(), b: corner }, on]));
    }
    // The arrow at the last point: square to the last arm on the arrows' side for an aligned line.
    let last_looks = match kind {
        SectionKind::Aligned => {
            let along = (last - points[n - 2]).normalized().unwrap_or(Vec2::X);
            match arrows {
                ArrowSide::Left => along.perp(),
                ArrowSide::Right => -along.perp(),
            }
        }
        _ => looks,
    };
    let mut letters = [Vec2::ZERO; 2];
    for (at, (end, way)) in [(first, looks), (last, last_looks)].into_iter().enumerate() {
        let tip = end + way * ARROW_MM;
        items.extend(arrow(end, tip, narrow)?);
        letters[at] = tip + way * (GAP_MM + reach(half, way));
    }
    Some(CuttingMarks { items, letters })
}

/// An auxiliary view's arrow on its parent, whose boundary on paper is `boundary` (centred on the
/// parent): outside it on the side the auxiliary view looks from, `from` (a unit, the side the viewer
/// is on), pointing back at the parent through the boundary's centre. Its items, and where the middle
/// of the letter `half` in size goes, beyond the arrow's tail. None for a boundary inside out.
pub(super) fn viewing_arrow(boundary: Aabb2, from: Vec2, half: Vec2, group: LineGroup) -> Option<(Vec<Item>, Vec2)> {
    let from = from.normalized()?;
    if boundary.is_empty() || !boundary.min.is_finite() || !boundary.max.is_finite() {
        return None;
    }
    let centre = boundary.center();
    let size = boundary.size() * 0.5;
    // The ray from the centre leaves the box through the side it reaches first.
    let along = |h: f64, c: f64| if c.abs() > 0.0 { h / c.abs() } else { f64::INFINITY };
    let to_edge = along(size.x, from.x).min(along(size.y, from.y));
    let tip = centre + from * (to_edge + OUTSIDE_MM);
    let tail = tip + from * ARROW_MM;
    let items = arrow(tail, tip, LineKind::Thin.width_mm(group))?;
    Some((items, tail + from * (GAP_MM + reach(half, from))))
}

/// An arrow from `tail` to `tip`, ending in a dimension's arrowhead, `width_mm` wide.
fn arrow(tail: Vec2, tip: Vec2, width_mm: f64) -> Option<Vec<Item>> {
    Leader { points: vec![tip, tail], landing_mm: None, terminator: ARROW, width_mm }.items().ok()
}

/// How far a box `half` in size each way reaches from its middle along the unit `way`.
fn reach(half: Vec2, way: Vec2) -> f64 {
    way.x.abs() * half.x + way.y.abs() * half.y
}

#[cfg(test)]
#[path = "drawing_scene_parent_marks_tests.rs"]
mod tests;
