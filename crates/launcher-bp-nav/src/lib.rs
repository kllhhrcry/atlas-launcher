use serde::{Deserialize, Serialize};

/// Cardinal controller/keyboard movement direction in Big Picture mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// Pure `std` spatial grid navigation model for Big Picture mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusGrid {
    pub columns: usize,
    pub item_count: usize,
    pub focused: usize,
}

impl FocusGrid {
    pub fn new(columns: usize, item_count: usize) -> Self {
        Self {
            columns: columns.max(1),
            item_count,
            focused: 0,
        }
    }

    /// Moves focus by one step, clamping vertically and wrapping horizontally within valid items.
    pub fn step(&mut self, dir: Direction) -> usize {
        if self.item_count == 0 {
            self.focused = 0;
            return 0;
        }
        let max_idx = self.item_count - 1;
        match dir {
            Direction::Right => {
                self.focused = (self.focused + 1) % self.item_count;
            }
            Direction::Left => {
                self.focused = if self.focused == 0 {
                    max_idx
                } else {
                    self.focused - 1
                };
            }
            Direction::Down => {
                self.focused = (self.focused + self.columns).min(max_idx);
            }
            Direction::Up => {
                self.focused = self.focused.saturating_sub(self.columns);
            }
        }
        self.focused
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_navigation_wraps_horizontally_and_clamps_vertically() {
        let mut g = FocusGrid::new(6, 12);
        assert_eq!(g.step(Direction::Left), 11);
        assert_eq!(g.step(Direction::Right), 0);
        assert_eq!(g.step(Direction::Down), 6);
        assert_eq!(g.step(Direction::Down), 11);
        assert_eq!(g.step(Direction::Up), 5);
    }
}
