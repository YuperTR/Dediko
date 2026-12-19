//! Mesajlardaki Markdown. Metin burada bir ağaca çevrilir; arayüz bu ağacı
//! doğrudan elemanlara çizer. HTML metni hiç üretilmediği için mesajın içine
//! zararlı kod konamaz.
//!
//! Desteklenenler: **kalın**, *italik*, ~~üstü çizili~~, ||spoiler||, `kod`,
//! ``` kod bloğu ```, `> alıntı`, bağlantılar, @kullanıcı ve @herkes.

/// İç içe biçimlerin en fazla derinliği; kötü niyetli metinlere karşı.
const MAX_DEPTH: usize = 8;

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Text(Vec<Inline>),
    Quote(Vec<Inline>),
    Code { lang: String, text: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Inline {
    Text(String),
    Bold(Vec<Inline>),
    Italic(Vec<Inline>),
    Strike(Vec<Inline>),
    Spoiler(Vec<Inline>),
    Code(String),
    /// Sadece `http://` ya da `https://` ile başlar.
    Link(String),
    /// Kullanıcı adı, yazıldığı gibi. Gerçekten var mı, metin bilmez.
    Mention(String),
    Everyone,
}

pub fn parse(content: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut rest = content;
    while let Some(start) = rest.find("```") {
        let after = &rest[start + 3..];
        let Some(end) = after.find("```") else { break };
        if after[..end].trim().is_empty() {
            break;
        }
        push_lines(&mut blocks, rest[..start].strip_suffix('\n').unwrap_or(&rest[..start]));
        let body = &after[..end];
        // İlk satır sadece bir kelimeyse dilin adıdır.
        let (lang, text) = match body.split_once('\n') {
            Some((first, text)) if first.chars().all(|c| c.is_ascii_alphanumeric() || "+-#_".contains(c)) => (first, text),
            _ => ("", body),
        };
        blocks.push(Block::Code { lang: lang.into(), text: text.trim_end().trim_start_matches('\n').into() });
        rest = &after[end + 3..];
        rest = rest.strip_prefix('\n').unwrap_or(rest);
    }
    push_lines(&mut blocks, rest);
    blocks
}

/// Ardışık alıntı satırlarını tek alıntıda, kalanları tek metinde toplar.
fn push_lines(blocks: &mut Vec<Block>, text: &str) {
    if text.is_empty() {
        return;
    }
    let mut group: Vec<&str> = Vec::new();
    let mut quoted = false;
    let mut flush = |group: &mut Vec<&str>, quoted: bool| {
        if group.is_empty() {
            return;
        }
        let chars: Vec<char> = group.join("\n").chars().collect();
        let inline = parse_inline(&chars, 0);
        blocks.push(if quoted { Block::Quote(inline) } else { Block::Text(inline) });
        group.clear();
    };
    for line in text.split('\n') {
        let (is_quote, line) = match line.strip_prefix("> ") {
            Some(l) => (true, l),
            None => (false, line),
        };
        if is_quote != quoted {
            flush(&mut group, quoted);
            quoted = is_quote;
        }
        group.push(line);
    }
    flush(&mut group, quoted);
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn starts_with(chars: &[char], at: usize, pat: &str) -> bool {
    let mut i = at;
    for p in pat.chars() {
        if chars.get(i) != Some(&p) {
            return false;
        }
        i += 1;
    }
    true
}

/// `mark`'ın `from`'dan sonraki kapanışı. İçi boş olamaz, boşlukla başlayıp bitemez.
fn closing(chars: &[char], from: usize, mark: &str) -> Option<usize> {
    let len = mark.chars().count();
    let c = mark.chars().next()?;
    if chars.get(from).is_none_or(|c| c.is_whitespace()) {
        return None;
    }
    let mut i = from + 1;
    while i + len <= chars.len() {
        if chars[i] == '\\' {
            i += 2;
            continue;
        }
        if starts_with(chars, i, mark) {
            let run = chars[i..].iter().take_while(|x| **x == c).count();
            // "**kalın *italik***": kapanış, aynı işaretlerin sonuncusudur.
            let at = i + run - len;
            let fits = if len == 1 { run == 1 || run == 3 } else { true };
            if fits && !chars[at - 1].is_whitespace() {
                return Some(at);
            }
            i += run;
            continue;
        }
        i += 1;
    }
    None
}

fn parse_inline(chars: &[char], depth: usize) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    let flush = |text: &mut String, out: &mut Vec<Inline>| {
        if !text.is_empty() {
            out.push(Inline::Text(std::mem::take(text)));
        }
    };

    while i < chars.len() {
        let c = chars[i];
        let after_word = i > 0 && is_word(chars[i - 1]);

        if c == '\\' && chars.get(i + 1).is_some_and(|n| n.is_ascii_punctuation()) {
            text.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if c == '`' {
            if let Some(len) = chars[i + 1..].iter().position(|x| *x == '`').filter(|len| *len > 0) {
                flush(&mut text, &mut out);
                out.push(Inline::Code(chars[i + 1..i + 1 + len].iter().collect()));
                i += len + 2;
                continue;
            }
        }
        if c == 'h' && !after_word {
            if let Some(len) = link_len(&chars[i..]) {
                flush(&mut text, &mut out);
                out.push(Inline::Link(chars[i..i + len].iter().collect()));
                i += len;
                continue;
            }
        }
        if c == '@' && !after_word {
            let name: String =
                chars[i + 1..].iter().take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-')).collect();
            // Cümle sonundaki nokta ada dahil değildir. Tire ve Türkçe harf rol adlarında olur.
            let name = name.trim_end_matches(['.', '-']).to_string();
            if !name.is_empty() {
                flush(&mut text, &mut out);
                i += 1 + name.chars().count();
                out.push(if name.eq_ignore_ascii_case("herkes") { Inline::Everyone } else { Inline::Mention(name) });
                continue;
            }
        }
        if depth < MAX_DEPTH {
            let found = [("**", false), ("__", true), ("~~", false), ("||", false), ("*", false), ("_", true)]
                .into_iter()
                .filter(|(mark, _)| starts_with(chars, i, mark))
                .find_map(|(mark, word)| {
                    let len = mark.len();
                    // Alt çizgi kelime içinde biçim değildir: dosya_adi_bu
                    if word && after_word {
                        return None;
                    }
                    let end = closing(chars, i + len, mark)?;
                    (!word || chars.get(end + len).is_none_or(|c| !is_word(*c))).then_some((mark, i + len, end))
                });
            if let Some((mark, start, end)) = found {
                flush(&mut text, &mut out);
                let inner = parse_inline(&chars[start..end], depth + 1);
                out.push(match mark {
                    "**" | "__" => Inline::Bold(inner),
                    "~~" => Inline::Strike(inner),
                    "||" => Inline::Spoiler(inner),
                    _ => Inline::Italic(inner),
                });
                i = end + mark.len();
                continue;
            }
            // Kapanmayan çift işaretin ikinci yarısı tek işaret sanılmasın.
            if chars.get(i + 1) == Some(&c) && matches!(c, '*' | '_') {
                text.push(c);
                text.push(c);
                i += 2;
                continue;
            }
        }
        text.push(c);
        i += 1;
    }
    flush(&mut text, &mut out);
    out
}

/// Bağlantının uzunluğu. Sondaki noktalama ve biçim işaretleri dahil edilmez.
fn link_len(chars: &[char]) -> Option<usize> {
    let scheme = ["https://", "http://"].into_iter().find(|s| starts_with(chars, 0, s))?.len();
    let mut len = chars.iter().take_while(|c| !c.is_whitespace() && !"<>\"`|".contains(**c)).count();
    while len > scheme && ".,!?;:'*~_".contains(chars[len - 1]) {
        len -= 1;
    }
    // "(https://ornek.com)" içindeki kapanan parantez
    if len > scheme && chars[len - 1] == ')' && !chars[..len].contains(&'(') {
        len -= 1;
    }
    (len > scheme).then_some(len)
}

/// Metinde anılan kullanıcı adları (küçük harfle, tekrarsız) ve @herkes var mı. Kod içindekiler sayılmaz.
pub fn mentions(content: &str) -> (Vec<String>, bool) {
    fn walk(list: &[Inline], names: &mut Vec<String>, everyone: &mut bool) {
        for x in list {
            match x {
                Inline::Mention(n) => {
                    let n = n.to_ascii_lowercase();
                    if !names.contains(&n) {
                        names.push(n);
                    }
                }
                Inline::Everyone => *everyone = true,
                Inline::Bold(v) | Inline::Italic(v) | Inline::Strike(v) | Inline::Spoiler(v) => walk(v, names, everyone),
                _ => {}
            }
        }
    }
    let (mut names, mut everyone) = (Vec::new(), false);
    for block in parse(content) {
        if let Block::Text(v) | Block::Quote(v) = &block {
            walk(v, &mut names, &mut everyone);
        }
    }
    (names, everyone)
}

/// Metindeki bağlantılar, tekrarsız. Kod ve spoiler içindekiler sayılmaz.
pub fn links(content: &str) -> Vec<String> {
    fn walk(list: &[Inline], out: &mut Vec<String>) {
        for x in list {
            match x {
                Inline::Link(url) if !out.contains(url) => out.push(url.clone()),
                Inline::Bold(v) | Inline::Italic(v) | Inline::Strike(v) => walk(v, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for block in parse(content) {
        if let Block::Text(v) | Block::Quote(v) = &block {
            walk(v, &mut out);
        }
    }
    out
}

/// Biçim işaretleri atılmış, tek satırlık kısa metin: listeler ve yanıt alıntıları için.
/// Spoiler'ların içeriği gösterilmez.
pub fn plain(content: &str, max: usize) -> String {
    plain_with(content, max, |_| None)
}

/// `plain` ile aynı; anılan kişilerin kullanıcı adı yerine `name_of`'un verdiği ad yazılır.
pub fn plain_with<'a>(content: &str, max: usize, name_of: impl Fn(&str) -> Option<&'a str>) -> String {
    fn walk<'a>(list: &[Inline], out: &mut String, name_of: &dyn Fn(&str) -> Option<&'a str>) {
        for x in list {
            match x {
                Inline::Text(s) | Inline::Code(s) | Inline::Link(s) => out.push_str(s),
                Inline::Mention(n) => {
                    out.push('@');
                    out.push_str(name_of(n).unwrap_or(n));
                }
                Inline::Everyone => out.push_str("@herkes"),
                Inline::Spoiler(_) => out.push_str("▒▒▒"),
                Inline::Bold(v) | Inline::Italic(v) | Inline::Strike(v) => walk(v, out, name_of),
            }
        }
    }
    let mut out = String::new();
    for block in parse(content) {
        match &block {
            Block::Text(v) | Block::Quote(v) => walk(v, &mut out, &name_of),
            Block::Code { text, .. } => out.push_str(text),
        }
        out.push(' ');
    }
    let line = out.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", line[..i].trim_end()),
        None => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> Inline {
        Inline::Text(s.into())
    }
    fn inline(s: &str) -> Vec<Inline> {
        match parse(s).pop() {
            Some(Block::Text(v)) => v,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn formats() {
        assert_eq!(inline("a **b** c"), vec![t("a "), Inline::Bold(vec![t("b")]), t(" c")]);
        assert_eq!(inline("*b* _c_"), vec![Inline::Italic(vec![t("b")]), t(" "), Inline::Italic(vec![t("c")])]);
        assert_eq!(inline("~~x~~||y||"), vec![Inline::Strike(vec![t("x")]), Inline::Spoiler(vec![t("y")])]);
        assert_eq!(inline("**a *b***"), vec![Inline::Bold(vec![t("a "), Inline::Italic(vec![t("b")])])]);
        assert_eq!(inline("***x***"), vec![Inline::Bold(vec![Inline::Italic(vec![t("x")])])]);
        assert_eq!(inline("`**a**`"), vec![Inline::Code("**a**".into())]);
    }

    #[test]
    fn plain_text_stays() {
        for s in ["5 * 3 * 2", "dosya_adi_bu", "**açık", "a ** b ** c", "||", "****", "``", "a@b.com", "@", "```", "``````", "\\"] {
            assert_eq!(inline(s), vec![t(s)], "{s}");
        }
        assert_eq!(inline(r"\*a\*"), vec![t("*a*")]);
    }

    #[test]
    fn blocks() {
        assert_eq!(
            parse("bak:\n```rust\nfn a() {}\n  b\n```\nson"),
            vec![
                Block::Text(vec![t("bak:")]),
                Block::Code { lang: "rust".into(), text: "fn a() {}\n  b".into() },
                Block::Text(vec![t("son")]),
            ]
        );
        assert_eq!(parse("```tek satır```"), vec![Block::Code { lang: "".into(), text: "tek satır".into() }]);
        assert_eq!(parse("> a\n> b\nc"), vec![Block::Quote(vec![t("a\nb")]), Block::Text(vec![t("c")])]);
    }

    #[test]
    fn link_tokens() {
        assert_eq!(inline("bak https://a.com/b_c_d."), vec![t("bak "), Inline::Link("https://a.com/b_c_d".into()), t(".")]);
        assert_eq!(inline("(http://a.com)"), vec![t("("), Inline::Link("http://a.com".into()), t(")")]);
        assert_eq!(inline("javascript:alert(1) https://"), vec![t("javascript:alert(1) https://")]);
        assert_eq!(inline("**https://a.com**"), vec![Inline::Bold(vec![Inline::Link("https://a.com".into())])]);
    }

    #[test]
    fn mention_names() {
        assert_eq!(mentions("@Ayse selam @b.c. ve **@ayse** `@kod`"), (vec!["ayse".into(), "b.c".into()], false));
        assert_eq!(mentions("@herkes"), (vec![], true));
        assert_eq!(mentions("```\n@herkes\n```"), (vec![], false));
    }

    #[test]
    fn plain_preview() {
        assert_eq!(plain("**a**\n> b ||gizli||", 50), "a b ▒▒▒");
        assert_eq!(plain("çok uzun metin", 3), "çok…");
    }

    /// Her metin çökmeden ve makul sürede ayrıştırılmalı.
    #[test]
    fn link_list() {
        assert_eq!(links("https://a.com **https://b.com** https://a.com ||https://c.com|| `https://d.com`"), ["https://a.com", "https://b.com"]);
    }

    #[test]
    fn hostile_input() {
        for pat in ["*", "_", "**a", "||", "`", "*a_", "> ", "\\", "~~||**__*_", "```", "@", "https://"] {
            let s: String = pat.chars().cycle().take(4000).collect();
            parse(&s);
            plain(&s, 100);
        }
    }
}
