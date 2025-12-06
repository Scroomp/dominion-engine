//! Spatial Hash Grid - O(1) entity lookups for combat detection
//!
//! Divides the game world into cells for efficient neighbor queries.
//! Reduces O(n²) combat detection to O(n * k) where k is local density.

use glam::Vec3;
use std::collections::HashMap;

/// Cell coordinate in the grid
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CellCoord {
    pub x: i32,
    pub z: i32,
}

impl CellCoord {
    pub fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }
    
    /// Get all 9 cells (self + 8 neighbors) for broad-phase collision
    pub fn neighbors(&self) -> [CellCoord; 9] {
        [
            CellCoord::new(self.x - 1, self.z - 1),
            CellCoord::new(self.x,     self.z - 1),
            CellCoord::new(self.x + 1, self.z - 1),
            CellCoord::new(self.x - 1, self.z),
            *self,
            CellCoord::new(self.x + 1, self.z),
            CellCoord::new(self.x - 1, self.z + 1),
            CellCoord::new(self.x,     self.z + 1),
            CellCoord::new(self.x + 1, self.z + 1),
        ]
    }
}

/// Spatial hash grid for fast entity lookups
pub struct SpatialGrid {
    cell_size: f32,
    cells: HashMap<CellCoord, Vec<usize>>,  // Cell -> entity indices
}

impl SpatialGrid {
    pub fn new(cell_size: f32) -> Self {
        Self {
            cell_size,
            cells: HashMap::new(),
        }
    }
    
    /// Clear all entities from grid (call at start of frame)
    pub fn clear(&mut self) {
        self.cells.clear();
    }
    
    /// Get cell coordinate for a world position
    pub fn world_to_cell(&self, pos: Vec3) -> CellCoord {
        CellCoord::new(
            (pos.x / self.cell_size).floor() as i32,
            (pos.z / self.cell_size).floor() as i32,
        )
    }
    
    /// Insert entity at position
    pub fn insert(&mut self, index: usize, pos: Vec3) {
        let cell = self.world_to_cell(pos);
        self.cells.entry(cell).or_default().push(index);
    }
    
    /// Get all entity indices in the same or neighboring cells
    pub fn query_nearby(&self, pos: Vec3) -> impl Iterator<Item = usize> + '_ {
        let cell = self.world_to_cell(pos);
        cell.neighbors()
            .into_iter()
            .flat_map(|c| self.cells.get(&c).into_iter().flatten().copied())
    }
    
    /// Get all entity indices in a specific radius (coarse check)
    /// Returns indices that MIGHT be in range - caller must do fine distance check
    pub fn query_radius(&self, pos: Vec3, radius: f32) -> impl Iterator<Item = usize> + '_ {
        let cell = self.world_to_cell(pos);
        let cell_radius = (radius / self.cell_size).ceil() as i32;
        
        // Query all cells within radius
        let mut cells_to_check = Vec::new();
        for dx in -cell_radius..=cell_radius {
            for dz in -cell_radius..=cell_radius {
                cells_to_check.push(CellCoord::new(cell.x + dx, cell.z + dz));
            }
        }
        
        cells_to_check.into_iter()
            .flat_map(move |c| self.cells.get(&c).into_iter().flatten().copied())
    }
    
    /// Build grid from entity positions (call once per frame)
    pub fn rebuild<I>(&mut self, entities: I)
    where
        I: Iterator<Item = (usize, Vec3)>,
    {
        self.clear();
        for (idx, pos) in entities {
            self.insert(idx, pos);
        }
    }
}

impl Default for SpatialGrid {
    fn default() -> Self {
        Self::new(50.0)  // 50-unit cells, good for ~40 unit attack ranges
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_cell_neighbors() {
        let cell = CellCoord::new(0, 0);
        let neighbors = cell.neighbors();
        assert_eq!(neighbors.len(), 9);
        assert!(neighbors.contains(&cell));
    }
    
    #[test]
    fn test_query_nearby() {
        let mut grid = SpatialGrid::new(10.0);
        grid.insert(0, Vec3::new(5.0, 0.0, 5.0));
        grid.insert(1, Vec3::new(15.0, 0.0, 5.0));  // Adjacent cell
        grid.insert(2, Vec3::new(100.0, 0.0, 100.0));  // Far away
        
        let nearby: Vec<_> = grid.query_nearby(Vec3::new(5.0, 0.0, 5.0)).collect();
        assert!(nearby.contains(&0));
        assert!(nearby.contains(&1));  // Adjacent
        assert!(!nearby.contains(&2));  // Too far
    }
}
