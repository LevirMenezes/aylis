//! O texto do `Memo` numa *piece table* (como no VS Code): o texto carregado fica intocado,
//! o que se digita vai para o fim de um segundo texto, só de acréscimos, e o documento é a
//! lista dos pedaços de um e de outro, em ordem.
//!
//! Numa `String` só, digitar no começo de um log de 2 GB movia os 2 GB a cada tecla (269 ms,
//! medido em 26/11), e o primeiro acréscimo dobrava a memória. Aqui uma edição mexe só na
//! lista dos pedaços: o custo cresce com o número de lugares editados, não com o tamanho.
//!
//! As posições são bytes do documento (o texto lido em ordem, como se fosse uma `String`).
//! Um trecho dentro de um pedaço sai emprestado, sem cópia; um que atravessa pedaços é
//! montado ([`TextBuffer::slice`]).

use std::borrow::Cow;
use std::fmt;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use aylis_core::{PropKind, PropValue, Result, prop::PropType};

/// Com mais pedaços que isso, o texto é juntado de novo num só (uma substituição em massa
/// que deixou centenas de milhares de pedaços não pesa nas edições seguintes).
const MAX_PIECES: usize = 1 << 16;

/// Um pedaço: um trecho do texto carregado ou do texto dos acréscimos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Piece {
    added: bool,
    start: usize,
    len: usize,
}

/// Identifica cada texto criado (o `Memo` sabe que o texto foi trocado por fora, sem lê-lo).
fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// O texto de um `Memo`: leia com [`slice`](Self::slice), [`chunks`](Self::chunks) ou
/// [`contents`](Self::contents) e mude com [`replace`](Self::replace). Converte de e para
/// `String` (`"abc".into()`, `to_string()`), e a propriedade `text` continua um texto.
pub struct TextBuffer {
    original: Rc<String>,
    added: String,
    pieces: Vec<Piece>,
    /// O byte do documento em que cada pedaço começa.
    starts: Vec<usize>,
    len: usize,
    id: u64,
    /// Sobe a cada edição.
    version: u64,
}

impl Default for TextBuffer {
    fn default() -> Self {
        Self::from(String::new())
    }
}

impl Clone for TextBuffer {
    /// O texto carregado é compartilhado (não copia os gigabytes); a cópia ganha outra
    /// identidade.
    fn clone(&self) -> Self {
        Self {
            original: self.original.clone(),
            added: self.added.clone(),
            pieces: self.pieces.clone(),
            starts: self.starts.clone(),
            len: self.len,
            id: next_id(),
            version: 0,
        }
    }
}

impl From<String> for TextBuffer {
    /// Sem cópia: a `String` passa a ser o texto carregado.
    fn from(text: String) -> Self {
        let len = text.len();
        let pieces = if len == 0 { Vec::new() } else { vec![Piece { added: false, start: 0, len }] };
        let starts = if len == 0 { Vec::new() } else { vec![0] };
        Self { original: Rc::new(text), added: String::new(), pieces, starts, len, id: next_id(), version: 0 }
    }
}

impl From<&str> for TextBuffer {
    fn from(text: &str) -> Self {
        Self::from(text.to_string())
    }
}

impl From<&String> for TextBuffer {
    fn from(text: &String) -> Self {
        Self::from(text.clone())
    }
}

impl From<TextBuffer> for String {
    fn from(text: TextBuffer) -> Self {
        text.into_string()
    }
}

impl TextBuffer {
    /// O tamanho em bytes.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Muda quando o texto é outro (criado ou copiado); as edições não mudam.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Sobe a cada edição.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Quantos pedaços (para conferir).
    pub fn piece_count(&self) -> usize {
        self.pieces.len()
    }

    fn piece_str(&self, i: usize) -> &str {
        let p = self.pieces[i];
        let source = if p.added { self.added.as_str() } else { self.original.as_str() };
        &source[p.start..p.start + p.len]
    }

    /// O pedaço que contém o byte `at` (o último, no fim do texto).
    fn piece_at(&self, at: usize) -> usize {
        self.starts.partition_point(|&s| s <= at).saturating_sub(1)
    }

    /// Os pedaços em ordem.
    pub fn chunks(&self) -> impl DoubleEndedIterator<Item = &str> + '_ {
        (0..self.pieces.len()).map(|i| self.piece_str(i))
    }

    /// O texto a partir do byte `from`, pedaço por pedaço.
    pub fn chunks_from(&self, from: usize) -> impl Iterator<Item = &str> + '_ {
        let from = from.min(self.len);
        let first = if self.pieces.is_empty() { 0 } else { self.piece_at(from) };
        (first..self.pieces.len()).map(move |i| {
            let s = self.piece_str(i);
            let skip = from.saturating_sub(self.starts[i]);
            &s[skip.min(s.len())..]
        })
    }

    /// O texto antes do byte `to`, do fim para o começo, pedaço por pedaço.
    pub fn chunks_before(&self, to: usize) -> impl Iterator<Item = &str> + '_ {
        let to = to.min(self.len);
        let last = if self.pieces.is_empty() || to == 0 { None } else { Some(self.piece_at(to - 1)) };
        let count = last.map_or(0, |l| l + 1);
        (0..count).rev().map(move |i| {
            let s = self.piece_str(i);
            let keep = (to - self.starts[i]).min(s.len());
            &s[..keep]
        })
    }

    /// O byte `n` caracteres depois do byte `from` (o fim, se não há tantos). Pelos bytes: o
    /// começo de cada caractere é o byte que não é de continuação (andar `chars()` pelos
    /// pedaços pesava na linha de 1 MB, chamado várias vezes por quadro).
    pub fn advance_chars(&self, from: usize, n: usize) -> usize {
        let mut left = n;
        let mut at = from.min(self.len);
        for chunk in self.chunks_from(at) {
            for (k, &b) in chunk.as_bytes().iter().enumerate() {
                if b & 0xC0 != 0x80 {
                    if left == 0 {
                        return at + k;
                    }
                    left -= 1;
                }
            }
            at += chunk.len();
        }
        at
    }

    /// Quantos caracteres há do byte `from` até o fim.
    pub fn count_chars_from(&self, from: usize) -> usize {
        self.chunks_from(from).map(|c| c.as_bytes().iter().filter(|&&b| b & 0xC0 != 0x80).count()).sum()
    }

    /// Os caracteres, do começo ao fim.
    pub fn chars(&self) -> impl Iterator<Item = char> + '_ {
        self.chunks().flat_map(str::chars)
    }

    /// Os caracteres a partir do byte `from`.
    pub fn chars_from(&self, from: usize) -> impl Iterator<Item = char> + '_ {
        self.chunks_from(from).flat_map(str::chars)
    }

    /// Os caracteres antes do byte `to`, do fim para o começo.
    pub fn chars_before(&self, to: usize) -> impl Iterator<Item = char> + '_ {
        self.chunks_before(to).flat_map(|s| s.chars().rev())
    }

    /// Os caracteres com o byte de cada um.
    pub fn char_indices(&self) -> impl Iterator<Item = (usize, char)> + '_ {
        (0..self.pieces.len()).flat_map(move |i| {
            let base = self.starts[i];
            self.piece_str(i).char_indices().map(move |(b, c)| (base + b, c))
        })
    }

    /// Os bytes `a..b` (emprestados quando estão num pedaço só).
    pub fn slice(&self, a: usize, b: usize) -> Cow<'_, str> {
        let (a, b) = (a.min(self.len), b.min(self.len));
        if a >= b {
            return Cow::Borrowed("");
        }
        let i = self.piece_at(a);
        let start = self.starts[i];
        let s = self.piece_str(i);
        if b - start <= s.len() {
            return Cow::Borrowed(&s[a - start..b - start]);
        }
        let mut out = String::with_capacity(b - a);
        for chunk in self.chunks_from(a) {
            let need = b - a - out.len();
            if chunk.len() >= need {
                out.push_str(&chunk[..need]);
                break;
            }
            out.push_str(chunk);
        }
        Cow::Owned(out)
    }

    pub fn starts_with(&self, prefix: &str) -> bool {
        prefix.len() <= self.len && self.slice(0, prefix.len()) == prefix
    }

    pub fn ends_with(&self, suffix: &str) -> bool {
        suffix.len() <= self.len && self.is_char_boundary(self.len - suffix.len()) && self.slice(self.len - suffix.len(), self.len) == suffix
    }

    /// O byte `at` é o começo de um caractere (ou o fim do texto).
    pub fn is_char_boundary(&self, at: usize) -> bool {
        if at >= self.len {
            return at == self.len;
        }
        let i = self.piece_at(at);
        self.piece_str(i).is_char_boundary(at - self.starts[i])
    }

    pub fn contains(&self, needle: &str) -> bool {
        self.contents().contains(needle)
    }

    /// O texto inteiro (emprestado quando é um pedaço só).
    pub fn contents(&self) -> Cow<'_, str> {
        match self.pieces.len() {
            0 => Cow::Borrowed(""),
            1 => Cow::Borrowed(self.piece_str(0)),
            _ => {
                let mut out = String::with_capacity(self.len);
                self.chunks().for_each(|c| out.push_str(c));
                Cow::Owned(out)
            }
        }
    }

    /// O texto inteiro numa `String`, sem copiar se ele é só o carregado.
    pub fn into_string(self) -> String {
        if self.pieces.len() == 1 && !self.pieces[0].added && self.pieces[0].len == self.original.len() {
            return Rc::try_unwrap(self.original).unwrap_or_else(|rc| (*rc).clone());
        }
        self.contents().into_owned()
    }

    /// Divide o pedaço que contém `at` (se `at` cai no meio dele); devolve o índice do
    /// primeiro pedaço que começa em `at`.
    fn split_at_byte(&mut self, at: usize) -> usize {
        if at >= self.len {
            return self.pieces.len();
        }
        let i = self.piece_at(at);
        let offset = at - self.starts[i];
        if offset == 0 {
            return i;
        }
        let p = self.pieces[i];
        self.pieces[i].len = offset;
        self.pieces.insert(i + 1, Piece { added: p.added, start: p.start + offset, len: p.len - offset });
        self.starts.insert(i + 1, at);
        i + 1
    }

    /// Troca os bytes `a..b` por `new` (`a` e `b` nas bordas dos caracteres).
    pub fn replace(&mut self, a: usize, b: usize, new: &str) {
        let (a, b) = (a.min(self.len), b.min(self.len).max(a.min(self.len)));
        if a == b && new.is_empty() {
            return;
        }
        self.version += 1;
        let j = self.split_at_byte(b);
        let before = self.pieces.len();
        let i = self.split_at_byte(a);
        let j = j + (self.pieces.len() - before);
        self.pieces.drain(i..j);
        self.starts.drain(i..j);
        let mut at = i;
        if !new.is_empty() {
            // Digitando em seguida: o pedaço anterior é o fim dos acréscimos e só cresce.
            let grows = i > 0 && {
                let p = self.pieces[i - 1];
                p.added && p.start + p.len == self.added.len()
            };
            if grows {
                self.pieces[i - 1].len += new.len();
                at = i - 1;
            } else {
                self.pieces.insert(i, Piece { added: true, start: self.added.len(), len: new.len() });
                self.starts.insert(i, 0);
            }
            self.added.push_str(new);
        }
        self.len = self.len - (b - a) + new.len();
        // Os começos, do pedaço editado em diante.
        let mut pos = if at == 0 { 0 } else { self.starts[at - 1] + self.pieces[at - 1].len };
        for k in at..self.pieces.len() {
            self.starts[k] = pos;
            pos += self.pieces[k].len;
        }
        if self.pieces.len() > MAX_PIECES {
            self.compact();
        }
    }

    /// Junta tudo num pedaço só.
    pub fn compact(&mut self) {
        let text = self.contents().into_owned();
        let (id, version) = (self.id, self.version);
        *self = Self::from(text);
        self.id = id;
        self.version = version;
    }
}

impl fmt::Display for TextBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.chunks().try_for_each(|c| f.write_str(c))
    }
}

impl fmt::Debug for TextBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.contents(), f)
    }
}

impl PartialEq<str> for TextBuffer {
    fn eq(&self, other: &str) -> bool {
        if self.len != other.len() {
            return false;
        }
        let mut at = 0;
        self.chunks().all(|c| {
            let same = other.as_bytes()[at..at + c.len()] == *c.as_bytes();
            at += c.len();
            same
        })
    }
}

impl PartialEq<&str> for TextBuffer {
    fn eq(&self, other: &&str) -> bool {
        self == *other
    }
}

impl PartialEq<String> for TextBuffer {
    fn eq(&self, other: &String) -> bool {
        self == other.as_str()
    }
}

impl PartialEq for TextBuffer {
    fn eq(&self, other: &TextBuffer) -> bool {
        self.len == other.len && self == &*other.contents()
    }
}

impl PropType for TextBuffer {
    const KIND: PropKind = PropKind::String;
    fn to_value(&self) -> PropValue {
        PropValue::String(self.to_string())
    }
    fn from_value(value: PropValue) -> Result<Self> {
        match value {
            PropValue::String(s) => Ok(Self::from(s)),
            other => other.to_str().map(Self::from),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As mesmas edições numa `String` e no texto em pedaços dão o mesmo resultado.
    #[test]
    fn edits_match_a_plain_string() {
        let mut plain = String::from("olá mundo\nsegunda linha\n👍🏽 fim");
        let mut text = TextBuffer::from(plain.clone());
        let mut seed = 7u64;
        let mut rnd = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n.max(1)
        };
        let words = ["", "x", "ção", "\n", "abc\ndef", "👍🏽"];
        for _ in 0..3000 {
            let bounds: Vec<usize> = plain.char_indices().map(|(b, _)| b).chain([plain.len()]).collect();
            let a = bounds[rnd(bounds.len())];
            let b = if rnd(3) == 0 { a } else { bounds[rnd(bounds.len())].max(a) };
            let w = words[rnd(words.len())];
            plain.replace_range(a..b, w);
            text.replace(a, b, w);
            assert_eq!(text.len(), plain.len());
            let (x, y) = (bounds[rnd(bounds.len())].min(plain.len()), bounds[rnd(bounds.len())].min(plain.len()));
            let (x, y) = (x.min(y), x.max(y));
            if plain.is_char_boundary(x) && plain.is_char_boundary(y) {
                assert_eq!(text.slice(x, y), &plain[x..y]);
                assert_eq!(text.chars_from(x).collect::<String>(), plain[x..]);
                assert_eq!(text.chars_before(y).collect::<String>(), plain[..y].chars().rev().collect::<String>());
            }
        }
        assert_eq!(text, plain);
        assert_eq!(text.char_indices().collect::<Vec<_>>(), plain.char_indices().collect::<Vec<_>>());
    }

    #[test]
    fn advancing_by_characters_crosses_pieces() {
        let mut text = TextBuffer::from("aé👍🏽b".to_string());
        text.replace(1, 1, "xç");
        let plain = "axçé👍🏽b";
        for from in plain.char_indices().map(|(b, _)| b).chain([plain.len()]) {
            for n in 0..10 {
                let want = plain[from..].char_indices().nth(n).map_or(plain.len(), |(b, _)| from + b);
                assert_eq!(text.advance_chars(from, n), want, "de {from}, {n}");
            }
            assert_eq!(text.count_chars_from(from), plain[from..].chars().count());
        }
    }

    #[test]
    fn typing_in_a_row_grows_one_piece() {
        let mut text = TextBuffer::from("abc def".to_string());
        for (i, c) in "xyz".chars().enumerate() {
            text.replace(3 + i, 3 + i, &c.to_string());
        }
        assert_eq!(text, "abcxyz def");
        assert_eq!(text.piece_count(), 3);
        // Apagar para trás e digitar de novo não cria pedaços novos à toa.
        text.replace(5, 6, "");
        text.replace(5, 5, "Z");
        assert_eq!(text, "abcxyZ def");
    }

    #[test]
    fn the_loaded_text_is_not_copied() {
        let s = "x".repeat(1000);
        let ptr = s.as_ptr();
        let text = TextBuffer::from(s);
        let back = text.into_string();
        assert_eq!(back.as_ptr(), ptr);
    }

    #[test]
    fn many_pieces_are_joined() {
        let mut text = TextBuffer::from("a".repeat(MAX_PIECES * 2 + 10));
        for i in 0..MAX_PIECES + 5 {
            text.replace(i * 2, i * 2 + 1, "b");
        }
        assert!(text.piece_count() < MAX_PIECES);
        assert_eq!(text.slice(0, 4), "baba");
    }
}
