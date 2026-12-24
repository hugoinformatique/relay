//! Fin du flux d'un terminal, numérotée octet par octet.

use std::collections::VecDeque;

#[derive(Debug)]
pub struct Ring {
    data: VecDeque<u8>,
    /// Position du premier octet conservé.
    start: u64,
    capacity: usize,
}

/// La position demandée n'est plus (ou pas encore) dans le tampon.
#[derive(Debug, PartialEq, Eq)]
pub struct Missing;

impl Ring {
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self { data: VecDeque::new(), start: 0, capacity }
    }

    /// Position du prochain octet à venir.
    #[must_use]
    pub fn end(&self) -> u64 {
        self.start + self.data.len() as u64
    }

    pub fn push(&mut self, bytes: &[u8]) {
        self.data.extend(bytes);
        let excess = self.data.len().saturating_sub(self.capacity);
        self.data.drain(..excess);
        self.start += excess as u64;
    }

    /// De la sortie a été manquée : toute position antérieure devient introuvable.
    pub fn skip(&mut self) {
        self.start = self.end() + 1;
        self.data.clear();
    }

    /// Au plus `limit` octets à partir de `position`. Vide si `position` est la fin du flux.
    pub fn read(&self, position: u64, limit: usize) -> Result<Vec<u8>, Missing> {
        if position < self.start || position > self.end() {
            return Err(Missing);
        }
        let from = usize::try_from(position - self.start).map_err(|_| Missing)?;
        let to = self.data.len().min(from.saturating_add(limit));
        Ok(self.data.range(from..to).copied().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_tail_and_its_numbering() {
        let mut ring = Ring::new(4);
        ring.push(b"abc");
        assert_eq!(ring.read(0, 10), Ok(b"abc".to_vec()));
        ring.push(b"def");
        assert_eq!(ring.end(), 6);
        assert_eq!(ring.read(2, 10), Ok(b"cdef".to_vec()));
        assert_eq!(ring.read(3, 2), Ok(b"de".to_vec()));
        assert_eq!(ring.read(6, 10), Ok(vec![]));
        assert_eq!(ring.read(1, 10), Err(Missing));
        assert_eq!(ring.read(7, 10), Err(Missing));
        ring.skip();
        assert_eq!((ring.read(6, 1), ring.read(7, 1)), (Err(Missing), Ok(vec![])));
        ring = Ring::new(4);
        ring.push(b"abcdef0123456789");
        assert_eq!((ring.end(), ring.read(12, 9)), (16, Ok(b"6789".to_vec())));
    }
}
