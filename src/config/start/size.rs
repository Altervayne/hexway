//! Tile sizes, locked: once written, a token means one footprint forever. The
//! footprint is in cells of Start's grid; how big a cell is belongs to `ui`.

// -- Crate Imports --
use super::footprint::Footprint;
use crate::config::look::parse_token;

/// A tile's footprint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileSize {
    /// 1 x 1 cells.
    Small,
    /// 2 x 2 cells.
    Medium,
    /// 4 x 2 cells.
    Wide,
    /// 4 x 4 cells.
    Large,
}

impl TileSize {
    const TOKENS: [(TileSize, &'static str); 4] = [
        (TileSize::Small, "small"),
        (TileSize::Medium, "medium"),
        (TileSize::Wide, "wide"),
        (TileSize::Large, "large"),
    ];

    /// Columns by rows.
    pub fn cells(self) -> (u32, u32) {
        match self {
            TileSize::Small => (1, 1),
            TileSize::Medium => (2, 2),
            TileSize::Wide => (4, 2),
            TileSize::Large => (4, 4),
        }
    }

    /// Its footprint on the grid.
    pub fn footprint(self) -> Footprint {
        let (columns, rows) = self.cells();
        Footprint { columns, rows }
    }

    /// The size whose footprint is `footprint`, if one is.
    pub fn of_footprint(footprint: Footprint) -> Option<TileSize> {
        Self::TOKENS
            .iter()
            .map(|(size, _)| *size)
            .find(|size| size.footprint() == footprint)
    }

    /// The token `settings.ini` writes.
    pub fn token(self) -> &'static str {
        Self::TOKENS
            .iter()
            .find(|(size, _)| *size == self)
            .map_or("medium", |(_, token)| token)
    }

    /// The next size up (`step` 1) or down (`step` -1), held at the ends:
    /// small, medium, wide, large.
    pub fn stepped(self, step: i32) -> TileSize {
        let index = Self::TOKENS
            .iter()
            .position(|(size, _)| *size == self)
            .unwrap_or(1) as i32;
        let next = (index + step).clamp(0, Self::TOKENS.len() as i32 - 1);
        Self::TOKENS[next as usize].0
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<TileSize, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "small, medium, wide, or large")
    }

    /// The largest size that fits inside `footprint`, small at the least:
    /// what a footprint no size has draws its face as.
    pub fn within(footprint: Footprint) -> TileSize {
        Self::TOKENS
            .iter()
            .rev()
            .map(|(size, _)| *size)
            .find(|size| {
                let (columns, rows) = size.cells();
                columns <= footprint.columns && rows <= footprint.rows
            })
            .unwrap_or(TileSize::Small)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::TileSize;

    #[test]
    fn each_token_names_its_locked_footprint() {
        assert_eq!(TileSize::parse("small").map(TileSize::cells), Ok((1, 1)));
        assert_eq!(TileSize::parse("MEDIUM").map(TileSize::cells), Ok((2, 2)));
        assert_eq!(TileSize::parse("wide").map(TileSize::cells), Ok((4, 2)));
        assert_eq!(TileSize::parse("large").map(TileSize::cells), Ok((4, 4)));
        assert!(TileSize::parse("tall").is_err());
    }
}
