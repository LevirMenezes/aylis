//! Uma lista de posições que andam juntas: as linhas do `Memo` (onde cada uma começa) e as
//! linhas visuais. Uma edição muda poucas entradas e faz todas as de depois andarem a mesma
//! distância; numa lista simples, isso reescrevia milhões de entradas a cada tecla (num log de
//! 200 MB, 6 ms por tecla, medido em 29/11).
//!
//! Aqui as entradas ficam em blocos, e cada bloco guarda o quanto as dele andaram: andar as de
//! depois de uma edição soma no bloco da edição só as dele e, nos outros, só o número do bloco.

/// Uma entrada que anda: `shift` soma o deslocamento.
pub(crate) trait Shift: Copy {
    type Delta: Copy + Default + PartialEq + std::fmt::Debug;
    fn shift(self, d: Self::Delta) -> Self;
    fn add(a: Self::Delta, b: Self::Delta) -> Self::Delta;
}

/// Quantas entradas por bloco.
const CHUNK: usize = 1024;

#[derive(Clone, Debug)]
struct Chunk<T: Shift> {
    /// As entradas sem o deslocamento do bloco.
    items: Vec<T>,
    delta: T::Delta,
}

impl<T: Shift> Chunk<T> {
    fn new(items: Vec<T>) -> Self {
        Self { items, delta: T::Delta::default() }
    }

    /// Passa o deslocamento para as entradas (antes de trocar alguma).
    fn settle(&mut self) {
        let d = self.delta;
        for t in &mut self.items {
            *t = t.shift(d);
        }
        self.delta = T::Delta::default();
    }
}

/// As entradas em blocos com o deslocamento de cada um (veja o módulo).
#[derive(Clone, Debug)]
pub(crate) struct Shifted<T: Shift> {
    chunks: Vec<Chunk<T>>,
    /// O índice da primeira entrada de cada bloco.
    starts: Vec<usize>,
    len: usize,
}

impl<T: Shift> Default for Shifted<T> {
    fn default() -> Self {
        Self { chunks: Vec::new(), starts: Vec::new(), len: 0 }
    }
}

impl<T: Shift> From<Vec<T>> for Shifted<T> {
    fn from(items: Vec<T>) -> Self {
        let mut s = Self { chunks: chunked(items), ..Self::default() };
        s.reindex(0);
        s
    }
}

/// Divide em blocos de `CHUNK`.
fn chunked<T: Shift>(items: Vec<T>) -> Vec<Chunk<T>> {
    if items.len() <= CHUNK {
        return if items.is_empty() { Vec::new() } else { vec![Chunk::new(items)] };
    }
    items.chunks(CHUNK).map(|c| Chunk::new(c.to_vec())).collect()
}

impl<T: Shift> Shifted<T> {
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Acrescenta no fim (montar a lista direto nos blocos, sem uma cópia no meio).
    pub(crate) fn push(&mut self, t: T) {
        if !self.chunks.last().is_some_and(|c| c.items.len() < CHUNK) {
            self.starts.push(self.len);
            self.chunks.push(Chunk::new(Vec::with_capacity(CHUNK)));
        }
        let last = self.chunks.last_mut().expect("um bloco");
        // A entrada chega na posição final: um bloco que andou passa o deslocamento antes.
        if last.delta != T::Delta::default() {
            last.settle();
        }
        last.items.push(t);
        self.len += 1;
    }

    /// Refaz os começos dos blocos a partir do bloco `from`.
    fn reindex(&mut self, from: usize) {
        self.starts.truncate(from);
        let mut at = if from == 0 { 0 } else { self.starts[from - 1] + self.chunks[from - 1].items.len() };
        for c in &self.chunks[from..] {
            self.starts.push(at);
            at += c.items.len();
        }
        self.len = at;
    }

    /// O bloco da entrada `i`.
    fn chunk_of(&self, i: usize) -> usize {
        self.starts.partition_point(|&s| s <= i).saturating_sub(1)
    }

    pub(crate) fn get(&self, i: usize) -> Option<T> {
        if i >= self.len {
            return None;
        }
        let c = &self.chunks[self.chunk_of(i)];
        let k = i - self.starts[self.chunk_of(i)];
        Some(c.items[k].shift(c.delta))
    }

    /// A entrada `i` (como `v[i]`: fora da lista é erro de programação).
    pub(crate) fn at(&self, i: usize) -> T {
        self.get(i).expect("índice fora da lista")
    }

    pub(crate) fn last(&self) -> Option<T> {
        self.len.checked_sub(1).and_then(|i| self.get(i))
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = T> + '_ {
        self.chunks.iter().flat_map(|c| c.items.iter().map(move |&t| t.shift(c.delta)))
    }

    /// As entradas de `i` em diante (sem andar pelas de antes: a pintura começa na primeira
    /// linha à vista, que num log enorme é a milionésima).
    pub(crate) fn iter_from(&self, i: usize) -> impl Iterator<Item = T> + '_ {
        let i = i.min(self.len);
        let c = if i == self.len { self.chunks.len() } else { self.chunk_of(i) };
        let skip = if c < self.chunks.len() { i - self.starts[c] } else { 0 };
        self.chunks[c..].iter().enumerate().flat_map(move |(n, ch)| {
            let from = if n == 0 { skip } else { 0 };
            ch.items[from..].iter().map(move |&t| t.shift(ch.delta))
        })
    }

    /// Como o `partition_point` das fatias: a lista está em ordem pelo que `pred` olha.
    pub(crate) fn partition_point(&self, mut pred: impl FnMut(&T) -> bool) -> usize {
        let c = self.chunks.partition_point(|ch| pred(&ch.items[0].shift(ch.delta)));
        if c == 0 {
            return 0;
        }
        let ch = &self.chunks[c - 1];
        self.starts[c - 1] + ch.items.partition_point(|t| pred(&t.shift(ch.delta)))
    }

    #[cfg(test)]
    pub(crate) fn to_vec(&self) -> Vec<T> {
        self.iter().collect()
    }

    /// Troca as entradas `a..b` por `new` (já nas posições finais).
    pub(crate) fn splice(&mut self, a: usize, b: usize, new: impl IntoIterator<Item = T>) {
        let (a, b) = (a.min(self.len), b.min(self.len).max(a.min(self.len)));
        if self.chunks.is_empty() {
            self.chunks = chunked(new.into_iter().collect());
            self.reindex(0);
            return;
        }
        let ca = if a == self.len { self.chunks.len() - 1 } else { self.chunk_of(a) };
        let cb = if b == a { ca } else { self.chunk_of(b - 1).max(ca) };
        for c in &mut self.chunks[ca..=cb] {
            c.settle();
        }
        let (sa, sb) = (self.starts[ca], self.starts[cb]);
        let mut items: Vec<T> = self.chunks[ca].items[..a - sa].to_vec();
        items.extend(new);
        items.extend_from_slice(&self.chunks[cb].items[(b - sb).min(self.chunks[cb].items.len())..]);
        // Um bloco que ficou pequeno junta com o seguinte (não acumula blocos minúsculos).
        let mut end = cb + 1;
        if items.len() < CHUNK / 4 && end < self.chunks.len() {
            self.chunks[end].settle();
            items.extend_from_slice(&self.chunks[end].items);
            end += 1;
        }
        let fresh = if items.len() <= 2 * CHUNK { if items.is_empty() { Vec::new() } else { vec![Chunk::new(items)] } } else { chunked(items) };
        self.chunks.splice(ca..end, fresh);
        self.reindex(ca);
    }

    /// Anda as entradas de `i` em diante.
    pub(crate) fn shift_from(&mut self, i: usize, d: T::Delta) {
        if i >= self.len {
            return;
        }
        let c = self.chunk_of(i);
        let k = i - self.starts[c];
        for t in &mut self.chunks[c].items[k..] {
            *t = t.shift(d);
        }
        for ch in &mut self.chunks[c + 1..] {
            ch.delta = T::add(ch.delta, d);
        }
    }
}

/// O começo de uma linha: o caractere e o byte.
impl Shift for (usize, usize) {
    type Delta = (isize, isize);
    fn shift(self, (dc, db): (isize, isize)) -> Self {
        ((self.0 as isize + dc) as usize, (self.1 as isize + db) as usize)
    }
    fn add(a: (isize, isize), b: (isize, isize)) -> (isize, isize) {
        (a.0 + b.0, a.1 + b.1)
    }
}

/// Uma lista em blocos, sem deslocamento: só o índice (o estado e as cores do realce de cada
/// linha). Trocar umas linhas no meio de milhões move só o bloco delas, e não a lista toda (o
/// Enter num fonte de um milhão de linhas movia as listas do realce: 3 ms, medido em 29/11).
#[derive(Clone, Debug)]
pub(crate) struct Blocks<T> {
    chunks: Vec<Vec<T>>,
    starts: Vec<usize>,
    len: usize,
}

impl<T> Default for Blocks<T> {
    fn default() -> Self {
        Self { chunks: Vec::new(), starts: Vec::new(), len: 0 }
    }
}

impl<T: Clone> Blocks<T> {
    /// `n` vezes `value`.
    pub(crate) fn filled(value: T, n: usize) -> Self {
        let mut b = Self::default();
        let mut left = n;
        while left > 0 {
            let k = left.min(CHUNK);
            b.chunks.push(vec![value.clone(); k]);
            left -= k;
        }
        b.reindex(0);
        b
    }

    pub(crate) fn len(&self) -> usize {
        self.len
    }

    fn reindex(&mut self, from: usize) {
        self.starts.truncate(from);
        let mut at = if from == 0 { 0 } else { self.starts[from - 1] + self.chunks[from - 1].len() };
        for c in &self.chunks[from..] {
            self.starts.push(at);
            at += c.len();
        }
        self.len = at;
    }

    fn chunk_of(&self, i: usize) -> usize {
        self.starts.partition_point(|&s| s <= i).saturating_sub(1)
    }

    pub(crate) fn get(&self, i: usize) -> Option<&T> {
        if i >= self.len {
            return None;
        }
        let c = self.chunk_of(i);
        self.chunks[c].get(i - self.starts[c])
    }

    pub(crate) fn get_mut(&mut self, i: usize) -> Option<&mut T> {
        if i >= self.len {
            return None;
        }
        let c = self.chunk_of(i);
        let k = i - self.starts[c];
        self.chunks[c].get_mut(k)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &T> + '_ {
        self.chunks.iter().flatten()
    }

    /// Troca as entradas `a..b` por `new`.
    pub(crate) fn splice(&mut self, a: usize, b: usize, new: impl IntoIterator<Item = T>) {
        let (a, b) = (a.min(self.len), b.min(self.len).max(a.min(self.len)));
        if self.chunks.is_empty() {
            let items: Vec<T> = new.into_iter().collect();
            self.chunks = items.chunks(CHUNK).map(<[T]>::to_vec).collect();
            self.reindex(0);
            return;
        }
        let ca = if a == self.len { self.chunks.len() - 1 } else { self.chunk_of(a) };
        let cb = if b == a { ca } else { self.chunk_of(b - 1).max(ca) };
        let (sa, sb) = (self.starts[ca], self.starts[cb]);
        let mut items: Vec<T> = self.chunks[ca][..a - sa].to_vec();
        items.extend(new);
        let tail = (b - sb).min(self.chunks[cb].len());
        items.extend_from_slice(&self.chunks[cb][tail..]);
        let mut end = cb + 1;
        if items.len() < CHUNK / 4 && end < self.chunks.len() {
            items.extend_from_slice(&self.chunks[end]);
            end += 1;
        }
        let fresh: Vec<Vec<T>> = if items.is_empty() { Vec::new() } else if items.len() <= 2 * CHUNK { vec![items] } else { items.chunks(CHUNK).map(<[T]>::to_vec).collect() };
        self.chunks.splice(ca..end, fresh);
        self.reindex(ca);
    }

    #[cfg(test)]
    pub(crate) fn to_vec(&self) -> Vec<T> {
        self.iter().cloned().collect()
    }
}

impl<T: Clone> std::ops::Index<usize> for Blocks<T> {
    type Output = T;
    fn index(&self, i: usize) -> &T {
        self.get(i).expect("índice fora da lista")
    }
}

impl<T: Clone> std::ops::IndexMut<usize> for Blocks<T> {
    fn index_mut(&mut self, i: usize) -> &mut T {
        self.get_mut(i).expect("índice fora da lista")
    }
}

impl<T: Clone> PartialEq<Vec<T>> for Blocks<T>
where
    T: PartialEq,
{
    fn eq(&self, other: &Vec<T>) -> bool {
        self.len == other.len() && self.iter().zip(other).all(|(a, b)| a == b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splices_and_shifts_match_a_vec() {
        let mut plain: Vec<(usize, usize)> = (0..5000).map(|i| (i * 2, i * 3)).collect();
        let mut s = Shifted::from(plain.clone());
        let mut seed = 3u64;
        let mut rnd = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n.max(1)
        };
        for _ in 0..2000 {
            let a = rnd(plain.len() + 1);
            let wide = rnd(4) == 0;
            let b = (a + rnd(if wide { 3000 } else { 3 })).min(plain.len());
            let many = rnd(5) == 0;
            let new: Vec<(usize, usize)> = (0..rnd(if many { 2500 } else { 4 })).map(|k| (k, k)).collect();
            plain.splice(a..b, new.iter().copied());
            s.splice(a, b, new);
            let from = rnd(plain.len() + 1);
            for e in plain.iter_mut().skip(from) {
                *e = (e.0 + 1, e.1 + 2);
            }
            s.shift_from(from, (1, 2));
            assert_eq!(s.len(), plain.len());
            if !plain.is_empty() {
                let i = rnd(plain.len());
                assert_eq!(s.get(i), Some(plain[i]));
            }
        }
        assert_eq!(s.to_vec(), plain);
        assert_eq!(s.last(), plain.last().copied());
        for from in [0, 1, 1023, 1024, plain.len() / 2, plain.len()] {
            assert_eq!(s.iter_from(from).collect::<Vec<_>>(), plain[from.min(plain.len())..]);
        }
    }

    #[test]
    fn blocks_splice_like_a_vec() {
        let mut plain: Vec<u32> = (0..5000).collect();
        let mut b = Blocks::filled(0u32, 0);
        b.splice(0, 0, plain.iter().copied());
        let mut seed = 11u64;
        let mut rnd = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n.max(1)
        };
        for k in 0..2000u32 {
            let a = rnd(plain.len() + 1);
            let wide = rnd(5) == 0;
            let e = (a + rnd(if wide { 2500 } else { 3 })).min(plain.len());
            let many = rnd(6) == 0;
            let new: Vec<u32> = (0..rnd(if many { 3000 } else { 3 }) as u32).map(|x| x + k * 10_000).collect();
            plain.splice(a..e, new.iter().copied());
            b.splice(a, e, new);
            assert_eq!(b.len(), plain.len());
            if !plain.is_empty() {
                let i = rnd(plain.len());
                assert_eq!(b[i], plain[i]);
                b[i] += 1;
                plain[i] += 1;
            }
        }
        assert_eq!(b.to_vec(), plain);
        assert_eq!(Blocks::filled(7u8, 3000).to_vec(), vec![7u8; 3000]);
    }

    #[test]
    fn partition_point_finds_like_a_slice() {
        let plain: Vec<(usize, usize)> = (0..10_000).map(|i| (i * 5, i)).collect();
        let mut s = Shifted::from(plain.clone());
        s.shift_from(0, (0, 0));
        for x in [0, 1, 4, 5, 6, 4999, 25_000, 49_995, 60_000] {
            assert_eq!(s.partition_point(|&(c, _)| c <= x), plain.partition_point(|&(c, _)| c <= x));
        }
        assert_eq!(Shifted::<(usize, usize)>::default().partition_point(|_| true), 0);
    }
}
