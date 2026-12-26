//! Repli d'un texte pour le comparer sans majuscules ni accents, en gardant de quoi revenir au texte
//! d'origine.

/// Ajoute la forme repliée d'un caractère : rien pour un accent isolé, deux lettres pour une ligature.
fn push(c: char, out: &mut String) {
    if c.is_ascii() {
        out.push(c.to_ascii_lowercase());
        return;
    }
    for lower in c.to_lowercase() {
        let plain = match lower {
            // Accents écrits à part.
            '\u{300}'..='\u{36f}' => "",
            'à'..='å' | 'ā' | 'ă' | 'ą' | 'ǎ' | 'ạ'..='ặ' => "a",
            'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
            'ď' | 'đ' | 'ð' => "d",
            'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' | 'ẹ'..='ệ' => "e",
            'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
            'ĥ' | 'ħ' => "h",
            'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' | 'ǐ' | 'ỉ' | 'ị' => "i",
            'ĵ' => "j",
            'ķ' => "k",
            'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
            'ñ' | 'ń' | 'ņ' | 'ň' => "n",
            'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' | 'ơ' | 'ǒ' | 'ọ'..='ợ' => "o",
            'ŕ' | 'ŗ' | 'ř' => "r",
            'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => "s",
            'ţ' | 'ť' | 'ŧ' | 'ț' => "t",
            'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' | 'ư' | 'ǔ' | 'ụ'..='ự' => {
                "u"
            }
            'ŵ' => "w",
            'ý' | 'ÿ' | 'ŷ' | 'ỳ'..='ỹ' => "y",
            'ź' | 'ż' | 'ž' => "z",
            'æ' => "ae",
            'œ' => "oe",
            'ß' => "ss",
            'þ' => "th",
            'ﬀ' => "ff",
            'ﬁ' => "fi",
            'ﬂ' => "fl",
            '’' | '‘' => "'",
            other => {
                out.push(other);
                continue;
            }
        };
        out.push_str(plain);
    }
}

pub(super) fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    text.chars().for_each(|c| push(c, &mut out));
    out
}

/// Replie une ligne JSON brute en décodant ses échappements (`é`, `\"`, `\n`), sans
/// l'analyser : un mot présent dans un de ses textes se trouve forcément dans le résultat.
pub(super) fn fold_json(line: &str, out: &mut String) {
    out.clear();
    let mut rest = line;
    while let Some(at) = rest.find('\\') {
        rest[..at].chars().for_each(|c| push(c, out));
        rest = &rest[at + 1..];
        let mut chars = rest.chars();
        let Some(escaped) = chars.next() else { return };
        rest = chars.as_str();
        match escaped {
            'n' | 't' | 'r' | 'b' | 'f' => out.push(' '),
            'u' => {
                if let Some(c) = unicode(&mut rest) {
                    push(c, out);
                }
            }
            other => push(other, out),
        }
    }
    rest.chars().for_each(|c| push(c, out));
}

/// Le caractère d'un `\uXXXX`, paire de substitution comprise ; `rest` commence après le `u`.
fn unicode(rest: &mut &str) -> Option<char> {
    let unit = |text: &str| u32::from_str_radix(text.get(..4)?, 16).ok();
    let high = unit(rest)?;
    *rest = &rest[4..];
    if !(0xd800..0xdc00).contains(&high) {
        return char::from_u32(high);
    }
    let low =
        rest.strip_prefix("\\u").and_then(unit).filter(|low| (0xdc00..0xe000).contains(low))?;
    *rest = &rest[6..];
    char::from_u32(0x10000 + ((high - 0xd800) << 10) + (low - 0xdc00))
}

/// Texte replié et, pour chacun de ses octets, les bornes du caractère d'origine.
pub(super) struct Folded {
    pub(super) text: String,
    spans: Vec<(usize, usize)>,
}

impl Folded {
    pub(super) fn new(original: &str) -> Self {
        let mut text = String::with_capacity(original.len());
        let mut spans: Vec<(usize, usize)> = Vec::with_capacity(original.len());
        for (start, c) in original.char_indices() {
            let end = start + c.len_utf8();
            let before = text.len();
            push(c, &mut text);
            if text.len() == before {
                // Un accent isolé appartient à la lettre qui le précède.
                let last = spans.last().map(|span| span.0);
                for span in spans.iter_mut().rev().take_while(|span| Some(span.0) == last) {
                    span.1 = end;
                }
            }
            spans.resize(text.len(), (start, end));
        }
        Self { text, spans }
    }

    /// La portion du texte d'origine qui correspond à `from..to` du texte replié, non vide.
    pub(super) fn original(&self, from: usize, to: usize) -> (usize, usize) {
        (self.spans[from].0, self.spans[to - 1].1)
    }

    /// Première position repliée à partir de l'octet `at` du texte d'origine.
    pub(super) fn after(&self, at: usize) -> usize {
        self.spans.partition_point(|span| span.0 < at)
    }
}
