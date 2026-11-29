use solidcore_record::{Seg2, Vec2};
use solidcraft_doc::drawing::cutting_line::{ArrowSide, SectionKind};
use solidcraft_geom::Aabb2;
use solidcraft_geom::paper::Item;
use solidcraft_geom::paper::line::{LineGroup, LineKind};

use super::*;

const HALF: Vec2 = Vec2::new(2.0, 2.5);

fn p(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

/// The solid strokes `width_mm` wide, each path's pieces.
fn solid(items: &[Item], width_mm: f64) -> Vec<Vec<Seg2>> {
    items
        .iter()
        .filter_map(|item| match item {
            Item::Stroke { path, width_mm: w, pattern: None, .. } if *w == width_mm => Some(path.clone()),
            _ => None,
        })
        .collect()
}

/// The arrowheads' tips: each filled triangle's first corner, as a leader's terminator draws it.
fn tips(items: &[Item]) -> Vec<Vec2> {
    items
        .iter()
        .filter_map(|item| match item {
            Item::Fill { region } => region.outer.segs.first().map(Seg2::start),
            _ => None,
        })
        .collect()
}

fn near(a: Vec2, b: Vec2) -> bool {
    (a - b).len() < 1e-9
}

/// A straight line from (0, 0) to (100, 0), its arrows on the left, so up: one narrow chain line
/// along it, a 6 mm wide piece in from each end, an 8 mm arrow up from each end (narrow shafts,
/// filled heads with their tips at (0, 8) and (100, 8)), and each letter's middle a gap and half its
/// height beyond its tip.
#[test]
fn a_full_cutting_line_has_wide_ends_arrows_and_letters() {
    let group = LineGroup::DEFAULT;
    let (narrow, wide) = (LineKind::Thin.width_mm(group), LineKind::Visible.width_mm(group));
    let marks = cutting_line(&[p(0.0, 0.0), p(100.0, 0.0)], SectionKind::Full, ArrowSide::Left, Vec2::Y, HALF, group).unwrap();
    let chain: Vec<&Item> = marks.items.iter().filter(|item| matches!(item, Item::Stroke { pattern: Some(_), .. })).collect();
    assert!(
        matches!(chain.as_slice(), [Item::Stroke { path, width_mm, .. }] if *width_mm == narrow && path.len() == 1 && near(path[0].start(), p(0.0, 0.0)) && near(path[0].end(), p(100.0, 0.0))),
        "{chain:?}"
    );
    let wides = solid(&marks.items, wide);
    assert_eq!(wides.len(), 2, "{wides:?}");
    assert!(wides.iter().any(|path| matches!(path.as_slice(), [seg] if near(seg.start(), p(0.0, 0.0)) && near(seg.end(), p(WIDE_MM, 0.0)))));
    assert!(
        wides.iter().any(|path| matches!(path.as_slice(), [seg] if near(seg.start(), p(100.0, 0.0)) && near(seg.end(), p(100.0 - WIDE_MM, 0.0))))
    );
    let heads = tips(&marks.items);
    assert_eq!(heads.len(), 2);
    assert!(near(heads[0], p(0.0, ARROW_MM)) && near(heads[1], p(100.0, ARROW_MM)), "{heads:?}");
    // The shafts run from the line's ends to the arrowheads' bases.
    let shafts = solid(&marks.items, narrow);
    assert_eq!(shafts.len(), 2, "{shafts:?}");
    assert!(shafts.iter().all(|path| path.iter().all(|seg| (seg.start().x - seg.end().x).abs() < 1e-9)), "upright: {shafts:?}");
    let beyond = ARROW_MM + crate::drawing_dimension_paper::GAP_MM + HALF.y;
    assert!(near(marks.letters[0], p(0.0, beyond)) && near(marks.letters[1], p(100.0, beyond)), "{:?}", marks.letters);
}

/// Arrows on the right of a line walked right to left point up too; on the right of one walked left
/// to right, down. A slanted line's arrows and letters go square to it, along `looks`.
#[test]
fn the_arrows_go_the_way_the_section_looks() {
    let group = LineGroup::DEFAULT;
    let down = cutting_line(&[p(0.0, 0.0), p(50.0, 0.0)], SectionKind::Full, ArrowSide::Right, -Vec2::Y, HALF, group).unwrap();
    assert!(tips(&down.items).iter().all(|tip| near(*tip - p(tip.x, 0.0), p(0.0, -ARROW_MM))), "{:?}", tips(&down.items));
    assert!(down.letters.iter().all(|letter| letter.y < -ARROW_MM));
    let looks = p(-1.0, 1.0).normalized().unwrap();
    let slanted = cutting_line(&[p(0.0, 0.0), p(30.0, 30.0)], SectionKind::Full, ArrowSide::Left, looks, HALF, group).unwrap();
    let heads = tips(&slanted.items);
    assert!(near(heads[0], looks * ARROW_MM) && near(heads[1], p(30.0, 30.0) + looks * ARROW_MM), "{heads:?}");
}

/// An offset line's turns are wide across each corner, 3 mm along each leg, as one path; its
/// arrows at both ends point the first leg's way. A wide piece is never longer than half its
/// segment, so a short leg's two pieces meet and don't overlap.
#[test]
fn an_offset_lines_turns_are_wide_and_short_legs_keep_their_pieces_apart() {
    let group = LineGroup::DEFAULT;
    let wide = LineKind::Visible.width_mm(group);
    let points = [p(0.0, 0.0), p(40.0, 0.0), p(40.0, 4.0), p(80.0, 4.0)];
    let marks = cutting_line(&points, SectionKind::Offset, ArrowSide::Left, Vec2::Y, HALF, group).unwrap();
    let wides = solid(&marks.items, wide);
    assert_eq!(wides.len(), 4, "two ends and two turns: {wides:?}");
    let turns: Vec<&Vec<Seg2>> = wides.iter().filter(|path| path.len() == 2).collect();
    assert_eq!(turns.len(), 2, "{wides:?}");
    // Across (40, 0): 3 mm back along the first leg, then 2 mm (half the 4 mm leg) up the step.
    assert!(near(turns[0][0].start(), p(37.0, 0.0)) && near(turns[0][0].end(), p(40.0, 0.0)) && near(turns[0][1].end(), p(40.0, 2.0)), "{turns:?}");
    assert!(near(turns[1][0].start(), p(40.0, 2.0)) && near(turns[1][1].end(), p(43.0, 4.0)), "{turns:?}");
    let heads = tips(&marks.items);
    assert!(near(heads[0], p(0.0, ARROW_MM)) && near(heads[1], p(80.0, 4.0 + ARROW_MM)), "{heads:?}");
    // A 4 mm line: each end's wide piece is 2 mm.
    let short = cutting_line(&[p(0.0, 0.0), p(4.0, 0.0)], SectionKind::Full, ArrowSide::Left, Vec2::Y, HALF, group).unwrap();
    let pieces = solid(&short.items, wide);
    assert!(pieces.iter().all(|path| (path[0].length() - 2.0).abs() < 1e-9), "{pieces:?}");
}

/// An aligned line's arrow at its last point goes square to its second arm, on the arrows' side.
#[test]
fn an_aligned_lines_last_arrow_is_square_to_its_arm() {
    let points = [p(-40.0, 0.0), p(0.0, 0.0), p(30.0, 30.0)];
    let marks = cutting_line(&points, SectionKind::Aligned, ArrowSide::Left, Vec2::Y, HALF, LineGroup::DEFAULT).unwrap();
    let heads = tips(&marks.items);
    let square = p(-1.0, 1.0).normalized().unwrap();
    assert!(near(heads[0], p(-40.0, ARROW_MM)) && near(heads[1], p(30.0, 30.0) + square * ARROW_MM), "{heads:?}");
}

/// Points that make no line on paper draw nothing: one point, two the same in a row, a point that
/// isn't finite or is off the paper's coordinates.
#[test]
fn a_cutting_line_that_isnt_one_draws_nothing() {
    let group = LineGroup::DEFAULT;
    for points in [vec![p(0.0, 0.0)], vec![p(0.0, 0.0), p(0.0, 0.0)], vec![p(0.0, 0.0), p(f64::NAN, 0.0)], vec![p(0.0, 0.0), p(1e9, 0.0)]] {
        assert!(cutting_line(&points, SectionKind::Full, ArrowSide::Left, Vec2::Y, HALF, group).is_none(), "{points:?}");
    }
}

/// An auxiliary view's arrow, viewed from above a 20 x 10 boundary round the origin: tip 4 mm above
/// its top, pointing down, tail 8 mm further up, the letter beyond the tail. From the right and from
/// a diagonal, it leaves the box through the side the ray from the centre reaches first.
#[test]
fn a_viewing_arrow_points_at_its_parent_from_outside_it() {
    let group = LineGroup::DEFAULT;
    let boundary = Aabb2 { min: p(-10.0, -5.0), max: p(10.0, 5.0) };
    let (items, letter) = viewing_arrow(boundary, Vec2::Y, HALF, group).unwrap();
    assert_eq!(tips(&items), [p(0.0, 5.0 + OUTSIDE_MM)]);
    let tail = 5.0 + OUTSIDE_MM + ARROW_MM;
    assert!(near(letter, p(0.0, tail + crate::drawing_dimension_paper::GAP_MM + HALF.y)), "{letter:?}");
    assert!(solid(&items, LineKind::Thin.width_mm(group)).iter().flatten().any(|seg| near(seg.end(), p(0.0, tail))));
    let (items, _) = viewing_arrow(boundary, Vec2::X, HALF, group).unwrap();
    assert_eq!(tips(&items), [p(10.0 + OUTSIDE_MM, 0.0)]);
    let diagonal = p(1.0, 1.0).normalized().unwrap();
    let (items, _) = viewing_arrow(boundary, diagonal * 3.0, HALF, group).unwrap();
    assert!(near(tips(&items)[0], diagonal * (5.0 * 2f64.sqrt() + OUTSIDE_MM)), "{:?}", tips(&items));
    assert!(viewing_arrow(Aabb2::EMPTY, Vec2::Y, HALF, group).is_none());
    assert!(viewing_arrow(boundary, Vec2::ZERO, HALF, group).is_none());
}
