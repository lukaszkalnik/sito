//! A grid of square tiles over an image, and the photo value taken from its
//! best tiles: a measure is judged per tile, so the part of the photo that
//! is in focus decides, not a blurred background or a plain sky.

/// Side of a tile, in pixels of the prepared image.
pub(crate) const TILE: u32 = 128;

/// Per-tile values of a measure over an image; the tiles on the right and
/// bottom edges may be cut short.
#[derive(Debug, Clone)]
pub(crate) struct TileGrid<T> {
    columns: u32,
    cells: Vec<T>,
}

impl<T: Default + Clone> TileGrid<T> {
    /// A grid covering a `width` × `height` image, every tile at its
    /// default value.
    pub(crate) fn new(width: u32, height: u32) -> Self {
        let columns = width.div_ceil(TILE);
        let rows = height.div_ceil(TILE);
        let count = usize::try_from(u64::from(columns) * u64::from(rows)).unwrap_or(0);
        Self {
            columns,
            cells: vec![T::default(); count],
        }
    }
}

impl<T> TileGrid<T> {
    /// The tile holding the pixel (`x`, `y`), if it lies inside the grid.
    pub(crate) fn tile_mut(&mut self, x: u32, y: u32) -> Option<&mut T> {
        if x / TILE >= self.columns {
            return None;
        }
        let index = u64::from(y / TILE) * u64::from(self.columns) + u64::from(x / TILE);
        self.cells.get_mut(usize::try_from(index).ok()?)
    }

    /// Every tile, row by row.
    pub(crate) fn tiles(&self) -> &[T] {
        &self.cells
    }
}

/// The mean of the lowest `share_percent` % of `values` (at least one), or
/// `None` with fewer than `min_tiles` values.
pub(crate) fn lowest_share_mean(
    mut values: Vec<f64>,
    share_percent: usize,
    min_tiles: usize,
) -> Option<f64> {
    if values.is_empty() || values.len() < min_tiles {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let count = (values.len() * share_percent)
        .div_ceil(100)
        .clamp(1, values.len());
    let lowest = values.get(..count)?;
    let sum: f64 = lowest.iter().sum();
    Some(sum / f64::from(u32::try_from(count).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_covers_cut_tiles() {
        let mut grid: TileGrid<u32> = TileGrid::new(300, 129);
        assert_eq!(grid.tiles().len(), 3 * 2);
        *grid.tile_mut(299, 128).unwrap() += 1;
        *grid.tile_mut(0, 0).unwrap() += 2;
        assert_eq!(grid.tiles(), &[2, 0, 0, 0, 0, 1]);
        assert!(grid.tile_mut(384, 0).is_none());
        assert!(grid.tile_mut(0, 256).is_none());
    }

    #[test]
    fn an_empty_image_has_no_tiles() {
        let mut grid: TileGrid<u32> = TileGrid::new(0, 0);
        assert_eq!(grid.tiles(), [0_u32; 0]);
        assert!(grid.tile_mut(0, 0).is_none());
    }

    #[test]
    fn the_lowest_tenth_decides() {
        let values: Vec<f64> = (0..20).rev().map(f64::from).collect();
        assert_eq!(lowest_share_mean(values, 10, 1), Some(0.5));
    }

    #[test]
    fn at_least_one_tile_counts() {
        assert_eq!(lowest_share_mean(vec![0.9, 0.2, 0.5], 10, 1), Some(0.2));
    }

    #[test]
    fn too_few_tiles_give_no_value() {
        assert_eq!(lowest_share_mean(vec![0.5; 3], 10, 4), None);
        assert_eq!(lowest_share_mean(Vec::new(), 10, 0), None);
    }
}
