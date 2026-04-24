#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NativeSoftwareCompositorRect {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) right: i32,
    pub(crate) bottom: i32,
}

impl NativeSoftwareCompositorRect {
    pub(crate) const fn width(self) -> i32 {
        self.right - self.left
    }

    pub(crate) const fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub(crate) fn intersect(
        self,
        other: Self,
    ) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    pub(crate) const fn is_empty(self) -> bool {
        self.width() <= 0 || self.height() <= 0
    }
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy)]
pub(crate) struct NativeSoftwareCompositorSurface<'pixels> {
    pub(crate) pixels: &'pixels [u32],
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) stride: usize,
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct NativeSoftwareCompositorTarget<'pixels> {
    pub(crate) pixels: &'pixels mut [u32],
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) stride: usize,
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) enum NativeSoftwareCompositeOp<'pixels> {
    FillRect {
        rect: NativeSoftwareCompositorRect,
        color: u32,
    },
    CopySurface {
        surface: NativeSoftwareCompositorSurface<'pixels>,
        destination_rect: NativeSoftwareCompositorRect,
    },
    ScaleSurfaceNearest {
        surface: NativeSoftwareCompositorSurface<'pixels>,
        destination_rect: NativeSoftwareCompositorRect,
    },
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn composite_operations(
    target: &mut NativeSoftwareCompositorTarget<'_>,
    operations: &[NativeSoftwareCompositeOp<'_>],
) {
    composite_operations_in_row_range(target, operations, 0, target.height as i32);
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn composite_operations_in_row_range(
    target: &mut NativeSoftwareCompositorTarget<'_>,
    operations: &[NativeSoftwareCompositeOp<'_>],
    row_start: i32,
    row_end: i32,
) {
    let target_bounds = NativeSoftwareCompositorRect {
        left: 0,
        top: row_start.max(0),
        right: target.width as i32,
        bottom: row_end.min(target.height as i32),
    };
    if target_bounds.is_empty() {
        return;
    }

    for composite_operation in operations {
        match composite_operation {
            NativeSoftwareCompositeOp::FillRect { rect, color } => fill_rect(target, *rect, target_bounds, *color),
            NativeSoftwareCompositeOp::CopySurface { surface, destination_rect } => copy_surface(target, *surface, *destination_rect, target_bounds),
            NativeSoftwareCompositeOp::ScaleSurfaceNearest { surface, destination_rect } => {
                scale_surface_nearest(target, *surface, *destination_rect, target_bounds)
            }
        }
    }
}

#[cfg_attr(not(test), allow(dead_code))]
fn fill_rect(
    target: &mut NativeSoftwareCompositorTarget<'_>,
    rect: NativeSoftwareCompositorRect,
    row_bounds: NativeSoftwareCompositorRect,
    color: u32,
) {
    let clipped_rect = rect.intersect(row_bounds);
    if clipped_rect.is_empty() {
        return;
    }

    for destination_row in clipped_rect.top..clipped_rect.bottom {
        let destination_start = destination_row as usize * target.stride + clipped_rect.left as usize;
        let destination_end = destination_start + clipped_rect.width() as usize;
        target.pixels[destination_start..destination_end].fill(color);
    }
}

#[cfg_attr(not(test), allow(dead_code))]
fn copy_surface(
    target: &mut NativeSoftwareCompositorTarget<'_>,
    surface: NativeSoftwareCompositorSurface<'_>,
    destination_rect: NativeSoftwareCompositorRect,
    row_bounds: NativeSoftwareCompositorRect,
) {
    let source_rect = NativeSoftwareCompositorRect {
        left: 0,
        top: 0,
        right: surface.width as i32,
        bottom: surface.height as i32,
    };
    let clipped_destination_rect = destination_rect
        .intersect(row_bounds)
        .intersect(NativeSoftwareCompositorRect {
            left: 0,
            top: 0,
            right: target.width as i32,
            bottom: target.height as i32,
        });
    if clipped_destination_rect.is_empty() {
        return;
    }

    let copy_width = clipped_destination_rect.width().min(source_rect.width()) as usize;
    let copy_height = clipped_destination_rect.height().min(source_rect.height()) as usize;
    for row_offset in 0..copy_height {
        let source_start = row_offset * surface.stride;
        let source_end = source_start + copy_width;
        let destination_row = clipped_destination_rect.top as usize + row_offset;
        let destination_start = destination_row * target.stride + clipped_destination_rect.left as usize;
        let destination_end = destination_start + copy_width;
        target.pixels[destination_start..destination_end].copy_from_slice(&surface.pixels[source_start..source_end]);
    }
}

#[cfg_attr(not(test), allow(dead_code))]
fn scale_surface_nearest(
    target: &mut NativeSoftwareCompositorTarget<'_>,
    surface: NativeSoftwareCompositorSurface<'_>,
    destination_rect: NativeSoftwareCompositorRect,
    row_bounds: NativeSoftwareCompositorRect,
) {
    let clipped_destination_rect = destination_rect
        .intersect(row_bounds)
        .intersect(NativeSoftwareCompositorRect {
            left: 0,
            top: 0,
            right: target.width as i32,
            bottom: target.height as i32,
        });
    if clipped_destination_rect.is_empty() {
        return;
    }

    let full_destination_width = destination_rect.width().max(1) as usize;
    let full_destination_height = destination_rect.height().max(1) as usize;

    for destination_row in clipped_destination_rect.top..clipped_destination_rect.bottom {
        let source_row_index = ((destination_row - destination_rect.top) as usize * surface.height) / full_destination_height;
        let destination_row_start = destination_row as usize * target.stride;
        for destination_column in clipped_destination_rect.left..clipped_destination_rect.right {
            let source_column_index = ((destination_column - destination_rect.left) as usize * surface.width) / full_destination_width;
            target.pixels[destination_row_start + destination_column as usize] = surface.pixels[source_row_index * surface.stride + source_column_index];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        NativeSoftwareCompositeOp, NativeSoftwareCompositorRect, NativeSoftwareCompositorSurface, NativeSoftwareCompositorTarget, composite_operations,
    };

    #[test]
    fn fill_rect_updates_only_the_requested_region() {
        let mut pixels = [0u32; 16];
        let mut target = NativeSoftwareCompositorTarget {
            pixels: &mut pixels,
            width: 4,
            height: 4,
            stride: 4,
        };

        composite_operations(
            &mut target,
            &[NativeSoftwareCompositeOp::FillRect {
                rect: NativeSoftwareCompositorRect {
                    left: 1,
                    top: 1,
                    right: 3,
                    bottom: 3,
                },
                color: 0xDEADBEEF,
            }],
        );

        assert_eq!(pixels[0], 0);
        assert_eq!(pixels[5], 0xDEADBEEF);
        assert_eq!(pixels[6], 0xDEADBEEF);
        assert_eq!(pixels[10], 0xDEADBEEF);
        assert_eq!(pixels[15], 0);
    }

    #[test]
    fn copy_surface_copies_source_pixels_into_destination() {
        let mut target_pixels = [0u32; 16];
        let source_pixels = [1u32, 2, 3, 4];
        let source = NativeSoftwareCompositorSurface {
            pixels: &source_pixels,
            width: 2,
            height: 2,
            stride: 2,
        };
        let mut target = NativeSoftwareCompositorTarget {
            pixels: &mut target_pixels,
            width: 4,
            height: 4,
            stride: 4,
        };

        composite_operations(
            &mut target,
            &[NativeSoftwareCompositeOp::CopySurface {
                surface: source,
                destination_rect: NativeSoftwareCompositorRect {
                    left: 1,
                    top: 1,
                    right: 3,
                    bottom: 3,
                },
            }],
        );

        assert_eq!(target_pixels[5], 1);
        assert_eq!(target_pixels[6], 2);
        assert_eq!(target_pixels[9], 3);
        assert_eq!(target_pixels[10], 4);
    }

    #[test]
    fn scale_surface_nearest_expands_source_pixels_across_destination_rows() {
        let mut target_pixels = [0u32; 16];
        let source_pixels = [1u32, 2, 3, 4];
        let source = NativeSoftwareCompositorSurface {
            pixels: &source_pixels,
            width: 2,
            height: 2,
            stride: 2,
        };
        let mut target = NativeSoftwareCompositorTarget {
            pixels: &mut target_pixels,
            width: 4,
            height: 4,
            stride: 4,
        };

        composite_operations(
            &mut target,
            &[NativeSoftwareCompositeOp::ScaleSurfaceNearest {
                surface: source,
                destination_rect: NativeSoftwareCompositorRect {
                    left: 0,
                    top: 0,
                    right: 4,
                    bottom: 4,
                },
            }],
        );

        assert_eq!(target_pixels[0], 1);
        assert_eq!(target_pixels[1], 1);
        assert_eq!(target_pixels[2], 2);
        assert_eq!(target_pixels[3], 2);
        assert_eq!(target_pixels[8], 3);
        assert_eq!(target_pixels[10], 4);
    }
}
