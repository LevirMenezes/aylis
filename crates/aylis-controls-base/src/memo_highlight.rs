//! O realce do `Memo` retomado da linha editada: o estado do começo de cada linha fica
//! guardado; uma edição troca só as linhas dela (as de depois andam junto, com os trechos e
//! os estados de antes) e o realce recomeça ali, até o estado bater de novo com o guardado
//! (dali em diante, o que estava certo continua certo). Num fonte de um milhão de linhas,
//! uma tecla realça poucas linhas, em vez de recomeçar do início.

use std::rc::Rc;

use crate::shifted::Blocks;

/// Os trechos coloridos de cada linha, em blocos (o Enter não move a lista toda).
pub(crate) type SpanLines = Blocks<Vec<Span>>;

use crate::syntax::{Carry, LineHighlighter, Span};
use crate::textmate::{Grammar, LineState};

/// Abaixo de quantos bytes uma linha nunca para pelo prazo: o realce de uma linha comum não
/// depende da máquina (nem de ela estar ocupada), e os testes dão sempre o mesmo resultado.
pub(super) const ALWAYS_TOKENIZED: usize = 1024;

/// As linhas realçadas e os estados, num estado `S` qualquer (o da gramática TextMate ou o do
/// realce embutido).
pub(super) struct Lines<S> {
    /// Os trechos de cada linha (vazio: ainda não feita; aparece na cor do texto).
    spans: Rc<Blocks<Vec<Span>>>,
    /// O estado no começo de cada linha (vale nas `valid` primeiras e nas faixas de `kept`).
    starts: Blocks<S>,
    /// Quantas linhas, de cima, já estão certas.
    valid: usize,
    /// O estado no começo da linha `valid`.
    next: S,
    /// Faixas depois de `valid` feitas numa sequência só, antes de uma edição: `[de, até)` e o
    /// estado no fim. Chegando numa delas com o mesmo estado guardado, pula até o fim.
    kept: Vec<(usize, usize, S)>,
    /// As linhas que passaram do prazo: o tamanho delas (em bytes) quando passaram, ou 0. Ficam
    /// sem cor até mudarem bastante (encolher para menos da metade), sem tentar de novo a cada
    /// tecla.
    slow: Blocks<usize>,
}

impl<S: Clone + Default + PartialEq> Lines<S> {
    fn new(lines: usize) -> Self {
        Self { spans: Rc::new(Blocks::filled(Vec::new(), lines)), starts: Blocks::filled(S::default(), lines), valid: 0, next: S::default(), kept: Vec::new(), slow: Blocks::filled(0, lines) }
    }

    fn lines(&self) -> usize {
        self.starts.len()
    }

    /// As linhas `[a, b)` viraram `count` linhas novas (as de depois andam junto).
    fn edit(&mut self, a: usize, b: usize, count: usize) {
        let b = b.min(self.lines());
        let a = a.min(b);
        let delta = count as isize - (b - a) as isize;
        let at = |i: usize| (i as isize + delta) as usize;
        let mut kept = Vec::with_capacity(self.kept.len() + 1);
        // O que estava certo depois do trecho vira uma faixa; o certo vai até a linha `a`.
        if a < self.valid {
            if b < self.valid {
                kept.push((b, self.valid, self.next.clone()));
            }
            self.next = self.starts[a].clone();
            self.valid = a;
        }
        for (f, t, end) in std::mem::take(&mut self.kept) {
            if t <= a || f >= b {
                kept.push((f, t, end));
                continue;
            }
            // A faixa cruza o trecho: fica o pedaço de antes (termina no começo de `a`) e o
            // de depois.
            if f < a {
                kept.push((f, a, self.starts[a].clone()));
            }
            if b < t {
                kept.push((b, t, end));
            }
        }
        for (f, t, _) in &mut kept {
            if *f >= b {
                *f = at(*f);
                *t = at(*t);
            }
        }
        kept.sort_by_key(|(f, _, _)| *f);
        self.kept = kept;
        self.starts.splice(a, b, std::iter::repeat_n(S::default(), count));
        Rc::make_mut(&mut self.spans).splice(a, b, std::iter::repeat_n(Vec::new(), count));
        // A linha lenta editada continua lenta: a marca vai para as linhas novas do trecho, e o
        // tamanho delas decide se tentam de novo.
        let slow = (a..b).filter_map(|i| self.slow.get(i).copied()).max().unwrap_or(0);
        self.slow.splice(a, b, std::iter::repeat_n(slow, count));
    }

    /// Anda o realce a partir de `valid` até o tempo acabar (`None`: até o fim). `line(i)` é
    /// o texto da linha `i`; `tokenize` realça uma linha a partir de um estado, até o prazo
    /// (`None`: passou do prazo). `line_budget`: o prazo de cada linha longa.
    fn resume<L: AsRef<str>>(
        &mut self,
        line: impl Fn(usize) -> L,
        mut tokenize: impl FnMut(&str, &mut S, Option<web_time::Instant>) -> Option<Vec<Span>>,
        budget: Option<std::time::Duration>,
        line_budget: Option<std::time::Duration>,
    ) -> bool {
        let n = self.lines();
        let deadline = budget.map(|b| web_time::Instant::now() + b);
        let spans = Rc::make_mut(&mut self.spans);
        let mut i = self.valid;
        let mut state = self.next.clone();
        let mut r = 0;
        let mut count = 0u32;
        while i < n {
            while r < self.kept.len() && self.kept[r].1 <= i {
                r += 1;
            }
            // Numa faixa feita antes, com o mesmo estado: dali até o fim dela, é igual.
            if let Some((f, t, end)) = self.kept.get(r)
                && *f <= i
                && self.starts[i] == state
            {
                state = end.clone();
                i = *t;
                r += 1;
                continue;
            }
            // Olha o relógio de tempos em tempos (ele custa mais que uma linha curta).
            count += 1;
            if count.is_multiple_of(32) && deadline.is_some_and(|d| web_time::Instant::now() >= d) {
                break;
            }
            self.starts[i] = state.clone();
            // Uma linha que passa do prazo (`line_budget`) fica na cor do texto, como no VS Code:
            // colorir de novo um JSON minificado de 50 MB a cada tecla levava 17 s (medido em
            // 26/11). A máquina lenta para antes da rápida; a linha comum nunca para.
            let owned = line(i);
            let text = owned.as_ref();
            let slow = self.slow[i] > 0 && text.len() >= self.slow[i] / 2;
            spans[i] = if slow {
                Vec::new()
            } else {
                let deadline = line_budget.filter(|_| text.len() >= ALWAYS_TOKENIZED).map(|b| web_time::Instant::now() + b);
                match tokenize(text, &mut state, deadline) {
                    Some(found) => {
                        self.slow[i] = 0;
                        found
                    }
                    None => {
                        self.slow[i] = text.len().max(1);
                        Vec::new()
                    }
                }
            };
            i += 1;
        }
        self.valid = i;
        self.next = state;
        // As faixas já passadas saem; a que ficou no meio começa onde parou.
        self.kept.retain(|(_, t, _)| *t > i);
        for (f, _, _) in &mut self.kept {
            *f = (*f).max(i);
        }
        i >= n
    }
}

/// O realce guardado de um texto: pela gramática TextMate ou pelo realce embutido.
#[derive(Default)]
pub(super) enum Highlight {
    #[default]
    None,
    Grammar { language: String, grammar: Rc<Grammar>, lines: Lines<LineState> },
    Builtin { language: String, highlighter: LineHighlighter, lines: Lines<Carry> },
}

impl Highlight {
    /// Começa do zero o realce de `language` num texto de `lines` linhas.
    pub(super) fn start(language: &str, lines: usize) -> Self {
        match crate::textmate::grammar_for(language) {
            Some(grammar) => Self::Grammar { language: language.to_string(), grammar, lines: Lines::new(lines) },
            None => Self::Builtin { language: language.to_string(), highlighter: LineHighlighter::new(language), lines: Lines::new(lines) },
        }
    }

    /// É o realce de `language` (pela gramática, se há uma registrada agora, senão o embutido).
    pub(super) fn is_for(&self, language: &str) -> bool {
        match self {
            Self::None => false,
            Self::Grammar { language: l, grammar, .. } => l == language && crate::textmate::grammar_for(language).is_some_and(|g| Rc::ptr_eq(&g, grammar)),
            Self::Builtin { language: l, .. } => l == language && crate::textmate::grammar_for(language).is_none(),
        }
    }

    /// Quantas linhas o realce tem.
    pub(super) fn lines(&self) -> usize {
        match self {
            Self::None => 0,
            Self::Grammar { lines, .. } => lines.lines(),
            Self::Builtin { lines, .. } => lines.lines(),
        }
    }

    /// As linhas `[a, b)` do texto viraram `count` linhas.
    pub(super) fn edit(&mut self, a: usize, b: usize, count: usize) {
        match self {
            Self::None => {}
            Self::Grammar { lines, .. } => lines.edit(a, b, count),
            Self::Builtin { lines, .. } => lines.edit(a, b, count),
        }
    }

    /// Anda o realce (veja [`Lines::resume`]); devolve os trechos e se chegou ao fim.
    /// `line_budget`: o prazo de cada linha longa (`None`: sem prazo).
    pub(super) fn resume<L: AsRef<str>>(&mut self, line: impl Fn(usize) -> L, budget: Option<std::time::Duration>, line_budget: Option<std::time::Duration>) -> (Rc<SpanLines>, bool) {
        match self {
            Self::None => (Rc::new(SpanLines::default()), true),
            Self::Grammar { grammar, lines, .. } => {
                let done = lines.resume(line, |text, state, deadline| grammar.tokenize_line_until(text, state, deadline), budget, line_budget);
                (lines.spans.clone(), done)
            }
            // O realce embutido é uma passada só (não para no meio): passou do prazo, a linha
            // fica sem cor e marcada, e a próxima tecla não paga de novo.
            Self::Builtin { highlighter, lines, .. } => {
                let tokenize = |text: &str, state: &mut Carry, deadline: Option<web_time::Instant>| {
                    let before = deadline.map(|_| state.clone());
                    let spans = highlighter.line(text, state);
                    match (deadline, before) {
                        (Some(d), Some(before)) if web_time::Instant::now() >= d => {
                            *state = before;
                            None
                        }
                        _ => Some(spans),
                    }
                };
                let done = lines.resume(line, tokenize, budget, line_budget);
                (lines.spans.clone(), done)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::TokenKind;

    /// Realça `text` inteiro de uma vez (a referência).
    fn whole(language: &str, text: &str) -> Vec<Vec<Span>> {
        let lines: Vec<&str> = text.split('\n').collect();
        let mut h = Highlight::start(language, lines.len());
        h.resume(|i| lines[i], None, None).0.to_vec()
    }

    /// Troca as linhas `[a, b)` de `before` por `new` e realça só a partir da edição.
    fn edited(language: &str, before: &str, a: usize, b: usize, new: &[&str]) -> (String, Vec<Vec<Span>>, usize) {
        let old: Vec<&str> = before.split('\n').collect();
        let mut h = Highlight::start(language, old.len());
        h.resume(|i| old[i], None, None);
        let mut lines: Vec<&str> = old.clone();
        lines.splice(a..b, new.iter().copied());
        h.edit(a, b, new.len());
        // Conta quantas linhas a retomada realça.
        let count = std::cell::Cell::new(0);
        let (spans, done) = h.resume(
            |i| {
                count.set(count.get() + 1);
                lines[i]
            },
            None,
            None,
        );
        assert!(done);
        (lines.join("\n"), spans.to_vec(), count.get())
    }

    /// Uma gramática TextMate mínima (comentário de bloco, texto e palavra-chave).
    const GRAMMAR: &str = r#"{"scopeName": "source.hltest", "patterns": [
        {"name": "comment.block.hltest", "begin": "/\\*", "end": "\\*/"},
        {"name": "string.quoted.hltest", "begin": "\"", "end": "\""},
        {"name": "keyword.hltest", "match": "\\b(let|fn)\\b"}]}"#;

    /// O realce embutido e o por gramática.
    fn languages() -> [&'static str; 2] {
        crate::textmate::register_grammar("hltest", GRAMMAR).unwrap();
        ["rust", "hltest"]
    }

    #[test]
    fn editing_a_line_retokenizes_only_until_the_state_matches() {
        let text = (0..2000).map(|i| format!("let x{i} = {i}; // linha")).collect::<Vec<_>>().join("\n");
        for language in languages() {
            let (after, spans, count) = edited(language, &text, 1000, 1001, &["let novo = \"texto\";"]);
            assert_eq!(spans, whole(language, &after), "{language}");
            assert!(count <= 3, "{language}: realçou {count} linhas para uma edição");
        }
    }

    #[test]
    fn opening_a_block_comment_recolors_the_rest_and_closing_it_restores() {
        let text = (0..50).map(|i| format!("fn f{i}() {{}}")).collect::<Vec<_>>().join("\n");
        for language in languages() {
            // Abre um comentário de bloco no meio: tudo depois vira comentário.
            let (after, spans, _) = edited(language, &text, 20, 21, &["/* aberto"]);
            assert_eq!(spans, whole(language, &after), "{language}");
            assert!(spans[40].iter().all(|s| s.kind == TokenKind::Comment), "{language}: {:?}", spans[40]);
            // Linhas inseridas e apagadas no meio de um texto já realçado.
            let (after, spans, _) = edited(language, &text, 10, 13, &["// a", "// b", "// c", "// d", "// e"]);
            assert_eq!(spans, whole(language, &after), "{language}");
            let (after, spans, _) = edited(language, &text, 10, 30, &["x"]);
            assert_eq!(spans, whole(language, &after), "{language}");
        }
    }

    #[test]
    fn several_edits_before_resuming_and_a_partial_run() {
        for language in languages() {
            several_edits(language);
        }
    }

    fn several_edits(language: &str) {
        let text = (0..3000).map(|i| if i % 7 == 0 { "/* começa".to_string() } else if i % 7 == 3 { "termina */ fn x() {}".to_string() } else { format!("let a{i} = \"s\";") }).collect::<Vec<_>>().join("\n");
        let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
        let mut h = Highlight::start(language, lines.len());
        h.resume(|i| lines[i].as_str(), None, None);
        // Várias edições seguidas, sem realçar entre elas, e depois uma retomada com pouco tempo
        // (para no meio) seguida de outra edição.
        for (a, b, new) in [(100usize, 101usize, vec!["/* outro"]), (2000, 2002, vec!["a", "b", "c"]), (50, 50 + 1, vec![]), (10, 11, vec!["x */"])] {
            let new: Vec<String> = new.into_iter().map(str::to_string).collect();
            let count = new.len();
            lines.splice(a..b, new);
            h.edit(a, b, count);
        }
        h.resume(|i| lines[i].as_str(), Some(std::time::Duration::ZERO), None);
        lines.splice(1500..1501, ["/* mais".to_string()]);
        h.edit(1500, 1501, 1);
        let (spans, done) = h.resume(|i| lines[i].as_str(), None, None);
        assert!(done);
        assert_eq!(*spans, whole(language, &lines.join("\n")), "{language}");
    }

    /// O prazo por linha: a linha comum é sempre colorida (mesmo com o prazo zerado); a longa
    /// que passa do prazo fica sem cor e marcada, não é tentada de novo depois de editada (a
    /// próxima tecla não paga de novo), e volta a ser tentada quando encolhe para menos da
    /// metade.
    #[test]
    fn the_slow_line_is_marked_and_not_retried() {
        let short = "let x = 1;".to_string();
        let long = "x".repeat(4 * ALWAYS_TOKENIZED);
        let lines = [short.clone(), long.clone()];
        let tries = std::cell::Cell::new(0);
        // Um realce "lento": passa do prazo sempre que há prazo.
        let tokenize = |text: &str, _: &mut Carry, deadline: Option<web_time::Instant>| {
            tries.set(tries.get() + 1);
            match deadline {
                Some(_) => None,
                None => Some(vec![Span { start: 0, end: text.chars().count(), kind: TokenKind::Keyword, scope: 0 }]),
            }
        };
        let zero = Some(std::time::Duration::ZERO);
        let mut l: Lines<Carry> = Lines::new(2);
        assert!(l.resume(|i| lines[i].as_str(), tokenize, None, zero));
        assert!(!l.spans[0].is_empty(), "a linha curta é colorida");
        assert!(l.spans[1].is_empty(), "a longa passou do prazo");
        assert_eq!(tries.get(), 2);

        // Uma tecla na linha longa: continua sem cor, sem tentar de novo.
        let edited = [short.clone(), format!("{long}y")];
        l.edit(1, 2, 1);
        assert!(l.resume(|i| edited[i].as_str(), tokenize, None, zero));
        assert!(l.spans[1].is_empty());
        assert_eq!(tries.get(), 2, "a linha lenta não foi tentada de novo");

        // Encolheu para menos da metade: tenta de novo (ainda longa, ainda lenta).
        let shrunk = [short.clone(), "x".repeat(ALWAYS_TOKENIZED + 10)];
        l.edit(1, 2, 1);
        assert!(l.resume(|i| shrunk[i].as_str(), tokenize, None, zero));
        assert_eq!(tries.get(), 3);

        // Sem prazo (0 na propriedade), qualquer linha é colorida.
        let mut free: Lines<Carry> = Lines::new(2);
        assert!(free.resume(|i| lines[i].as_str(), tokenize, None, None));
        assert!(!free.spans[1].is_empty());
    }

    /// A gramática para no meio de uma linha enorme quando passa do prazo, e o estado da
    /// linha seguinte é o de antes dela.
    #[test]
    fn the_grammar_stops_in_the_middle_of_a_huge_line() {
        let source = r#"{"scopeName": "source.tiny-json", "patterns": [{"match": "\"[^\"]*\"", "name": "string.quoted"}, {"match": "[0-9]+", "name": "constant.numeric"}, {"match": "true|false", "name": "constant.language"}]}"#;
        crate::textmate::register_grammar("tiny-json", source).unwrap();
        let grammar = crate::textmate::grammar_for("tiny-json").unwrap();
        let line = format!("[{}]", r#"{"id":1,"nome":"Cliente","ativo":true},"#.repeat(200_000));
        let mut state = LineState::default();
        let before = state.clone();
        let started = web_time::Instant::now();
        let spans = grammar.tokenize_line_until(&line, &mut state, Some(web_time::Instant::now() + std::time::Duration::from_millis(5)));
        assert!(spans.is_none(), "passou do prazo");
        assert!(started.elapsed() < std::time::Duration::from_secs(2), "parou no meio: {:?}", started.elapsed());
        assert!(state == before);
    }
}
