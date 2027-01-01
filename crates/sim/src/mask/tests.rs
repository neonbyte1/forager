use std::sync::Arc;

use glam::{Vec2, vec2};

use super::{Mask, Shape, Silhouette};
use crate::map::Area;

/// A four by four box whose top left and bottom right quarters collide.
fn checked() -> Silhouette {
    let pixels = (0..16)
        .map(|number| (number % 4 < 2) == (number / 4 < 2))
        .collect();

    Silhouette {
        extent: area((0.0, 0.0), (4.0, 4.0)),
        masks: vec![Mask::new(4, 4, pixels).unwrap()],
    }
}

fn area(min: (f32, f32), max: (f32, f32)) -> Area {
    Area {
        min: min.into(),
        max: max.into(),
    }
}

#[test]
fn a_mask_needs_a_value_for_every_pixel() {
    assert!(Mask::new(4, 4, vec![true; 15]).is_none());
    assert!(Mask::new(0, 4, Vec::new()).is_none());
    assert!(Mask::new(usize::MAX, 2, vec![true]).is_none());
}

#[test]
fn the_empty_parts_of_a_box_touch_nothing() {
    let silhouette = checked();
    let shape = silhouette.shape(silhouette.extent, 0);
    let corner = area((2.0, 0.0), (4.0, 2.0));

    assert!(shape.contains(vec2(1.0, 1.0)));
    assert!(!shape.contains(vec2(3.0, 1.0)));
    assert!(!shape.overlaps(corner));
    assert!(Shape::solid(silhouette.extent).overlaps(corner));
    assert!(shape.overlaps(area((1.0, 0.0), (3.0, 2.0))));
    assert!(!shape.meets(Shape::solid(corner)));
    assert!(!Shape::solid(corner).meets(shape));
}

#[test]
fn two_masks_meet_only_where_both_are_filled() {
    let silhouette = checked();
    let here = silhouette.shape(silhouette.extent, 0);
    let beside = silhouette.shape(silhouette.extent.at(vec2(2.0, 0.0)), 0);
    let diagonal = silhouette.shape(silhouette.extent.at(vec2(2.0, 2.0)), 0);

    assert!(!here.meets(beside));
    assert!(here.meets(diagonal));
}

#[test]
fn reach_and_lines_are_measured_to_the_filled_pixels() {
    let silhouette = checked();
    let shape = silhouette.shape(silhouette.extent, 0);
    let above_the_hole = vec2(3.5, -0.5);

    assert!(Shape::solid(silhouette.extent).within(above_the_hole, 1.0));
    assert!(!shape.within(above_the_hole, 1.0));
    assert!(shape.within(above_the_hole, 1.6));
    assert!(!shape.crosses(vec2(3.5, -2.0), vec2(3.5, 1.5)));
    assert!(shape.crosses(vec2(3.5, -2.0), vec2(3.5, 6.0)));
    assert!(!shape.crosses(vec2(9.0, -2.0), vec2(9.0, 6.0)));
}

#[test]
fn a_mask_stretches_with_its_box_and_turns_with_the_frame() {
    let mut silhouette = checked();

    silhouette
        .masks
        .push(Mask::new(1, 2, vec![false, true]).unwrap());

    let silhouette = Arc::new(silhouette);
    let large = area((0.0, 0.0), (8.0, 8.0));

    assert!(silhouette.shape(large, 0).contains(vec2(3.0, 3.0)));
    assert!(!silhouette.shape(large, 0).contains(vec2(5.0, 1.0)));
    assert!(!silhouette.shape(large, 1).contains(vec2(1.0, 1.0)));
    assert!(silhouette.shape(large, 1).contains(vec2(1.0, 7.0)));
    assert!(!silhouette.shape(large, 2).contains(Vec2::new(1.0, 7.0)));
}
