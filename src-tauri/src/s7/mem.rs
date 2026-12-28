//! The memory of the CPU: all areas one behind the other, so that a place whose area is
//! known has one single address.

#[cfg(test)]
use super::ir::LOCALS;

/// Room for the temporary variables of the blocks that run.
pub const STACK: usize = 4 << 20;

#[derive(Debug, Clone, Default)]
pub struct Mem {
    pub bytes: Vec<u8>,
    /// Begin and length of every area in bytes.
    spans: Vec<(u32, u32)>,
}

impl Mem {
    pub fn new<'a>(areas: impl Iterator<Item = &'a [u8]>) -> Self {
        let mut out = Self::default();
        for area in areas {
            // Words of one area do not share eight bytes with the next one.
            out.bytes.resize(out.bytes.len().div_ceil(8) * 8, 0);
            out.spans.push((out.bytes.len() as u32, area.len() as u32));
            out.bytes.extend_from_slice(area);
        }
        out
    }

    pub fn len(&self) -> usize {
        self.spans.len()
    }

    #[inline]
    fn span(&self, area: usize) -> Option<(usize, usize)> {
        let (begin, len) = self.spans.get(area)?;
        Some((*begin as usize, *begin as usize + *len as usize))
    }

    #[inline]
    pub fn get(&self, area: usize) -> Option<&[u8]> {
        let (begin, end) = self.span(area)?;
        self.bytes.get(begin..end)
    }

    #[inline]
    pub fn get_mut(&mut self, area: usize) -> Option<&mut [u8]> {
        let (begin, end) = self.span(area)?;
        self.bytes.get_mut(begin..end)
    }

    /// The first bit of an area.
    #[inline]
    pub fn begin(&self, area: u32) -> Option<u32> {
        self.spans.get(area as usize).map(|(begin, _)| begin * 8)
    }

    pub fn bits(&self, area: u32) -> u32 {
        self.spans.get(area as usize).map_or(0, |(_, len)| len * 8)
    }

    /// Bytes within or between areas; the two places can overlap.
    pub fn copy(&mut self, from: (usize, usize), to: (usize, usize), n: usize) -> Option<()> {
        let place = |(area, at): (usize, usize)| {
            let (begin, end) = self.span(area)?;
            let first = begin.checked_add(at)?;
            (first.checked_add(n)? <= end).then_some(first)
        };
        let (a, b) = (place(from)?, place(to)?);
        self.bytes.copy_within(a..a + n, b);
        Some(())
    }

    /// Whether two memories hold the same, apart from temporary variables.
    #[cfg(test)]
    pub fn differs(&self, other: &Self) -> Option<(usize, usize)> {
        (0..self.len())
            .filter(|a| *a != LOCALS as usize)
            .find_map(|area| {
                let (x, y) = (self.get(area)?, other.get(area)?);
                let at = x.iter().zip(y).position(|(a, b)| a != b)?;
                Some((area, at))
            })
    }
}
