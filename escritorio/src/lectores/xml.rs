//! DOM XML mínimo y rápido para los historiales de iPoker: decodificación de entidades
//! (predefinidas y referencias numéricas; cualquier otra es error), normalización de espacios
//! en atributos y de CRLF, CDATA, comentarios / PIs / doctype ignorados, errores de forma ->
//! Err.

use super::util::{perr, R};
use std::borrow::Cow;

pub struct Elem<'a> {
    pub tag: &'a str,
    pub attrs: Vec<(&'a str, Cow<'a, str>)>,
    /// `text`: character data before the first child (None when empty)
    pub text: Option<Cow<'a, str>>,
    pub children: Vec<usize>,
}

pub struct Doc<'a> {
    pub nodes: Vec<Elem<'a>>,
    pub root: usize,
}

#[inline]
fn is_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n')
}

fn decode_entities(s: &str, attr: bool) -> R<Cow<'_, str>> {
    let needs = s.bytes().any(|b| b == b'&' || b == b'\r' || (attr && (b == b'\n' || b == b'\t')));
    if !needs {
        return Ok(Cow::Borrowed(s));
    }
    let mut out = String::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    let mut last = 0;
    while i < b.len() {
        let c = b[i];
        if c == b'&' {
            out.push_str(&s[last..i]);
            let e = s[i..].find(';').ok_or_else(|| super::ParseError("iPoker XML: not well-formed (invalid token)".into()))?;
            let name = &s[i + 1..i + e];
            match name {
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "amp" => out.push('&'),
                "apos" => out.push('\''),
                "quot" => out.push('"'),
                _ => {
                    let v = if let Some(h) = name.strip_prefix("#x") {
                        u32::from_str_radix(h, 16).ok()
                    } else if let Some(d) = name.strip_prefix('#') {
                        d.parse::<u32>().ok()
                    } else {
                        return perr(format!("iPoker XML: undefined entity &{name};"));
                    };
                    let ch = v.and_then(char::from_u32).filter(|&c| {
                        c == '\t' || c == '\n' || c == '\r' || (c >= ' ' && !matches!(c as u32, 0xFFFE | 0xFFFF))
                    });
                    match ch {
                        Some(c) => out.push(c),
                        None => return perr("iPoker XML: reference to invalid character number"),
                    }
                }
            }
            i += e + 1;
            last = i;
            continue;
        }
        if c == b'\r' {
            out.push_str(&s[last..i]);
            let skip_lf = b.get(i + 1) == Some(&b'\n');
            out.push(if attr { ' ' } else { '\n' });
            i += if skip_lf { 2 } else { 1 };
            last = i;
            continue;
        }
        if attr && (c == b'\n' || c == b'\t') {
            out.push_str(&s[last..i]);
            out.push(' ');
            i += 1;
            last = i;
            continue;
        }
        i += 1;
    }
    out.push_str(&s[last..]);
    Ok(Cow::Owned(out))
}

/// Más atributos por etiqueta (iPoker usa una docena): así ver si un atributo se repite no se
/// vuelve cuadrático.
pub const MAX_ATRIBUTOS: usize = 256;

fn bad<T>(what: &str) -> R<T> {
    perr(format!("iPoker XML: {what}"))
}

impl<'a> Doc<'a> {
    pub fn parse(s: &'a str) -> R<Doc<'a>> {
        let b = s.as_bytes();
        let mut nodes: Vec<Elem<'a>> = Vec::new();
        let mut stack: Vec<usize> = Vec::new();
        let mut root: Option<usize> = None;
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'<' {
                let r = &s[i..];
                if r.starts_with("<!--") {
                    let e = r.find("-->").ok_or(()).or_else(|_| bad("unclosed comment"))?;
                    i += e + 3;
                    continue;
                }
                if r.starts_with("<![CDATA[") {
                    let e = r.find("]]>").ok_or(()).or_else(|_| bad("unclosed CDATA"))?;
                    let data = &r[9..e];
                    match stack.last() {
                        Some(&top) => {
                            if nodes[top].children.is_empty() {
                                let t = nodes[top].text.take();
                                let mut t = t.map(|x| x.into_owned()).unwrap_or_default();
                                t.push_str(&data.replace("\r\n", "\n").replace('\r', "\n"));
                                nodes[top].text = if t.is_empty() { None } else { Some(Cow::Owned(t)) };
                            }
                        }
                        None => return bad("syntax error"),
                    }
                    i += e + 3;
                    continue;
                }
                if r.starts_with("<!") {
                    // doctype (skip, with an optional internal subset)
                    let mut depth = 0i32;
                    let mut j = 2;
                    let rb = r.as_bytes();
                    while j < rb.len() {
                        match rb[j] {
                            b'[' => depth += 1,
                            b']' => depth -= 1,
                            b'>' if depth <= 0 => break,
                            _ => {}
                        }
                        j += 1;
                    }
                    if j >= rb.len() {
                        return bad("unclosed token");
                    }
                    i += j + 1;
                    continue;
                }
                if r.starts_with("<?") {
                    let e = r.find("?>").ok_or(()).or_else(|_| bad("unclosed token"))?;
                    i += e + 2;
                    continue;
                }
                if r.starts_with("</") {
                    let e = r.find('>').ok_or(()).or_else(|_| bad("unclosed token"))?;
                    let name = r[2..e].trim_end_matches(|c: char| is_ws(c as u8));
                    let top = stack.pop().ok_or(()).or_else(|_| bad("mismatched tag"))?;
                    if nodes[top].tag != name {
                        return bad("mismatched tag");
                    }
                    i += e + 1;
                    continue;
                }
                // start tag
                let rb = r.as_bytes();
                let mut j = 1;
                while j < rb.len() && !is_ws(rb[j]) && rb[j] != b'>' && rb[j] != b'/' {
                    j += 1;
                }
                let tag = &r[1..j];
                if tag.is_empty() {
                    return bad("not well-formed (invalid token)");
                }
                let mut attrs = Vec::new();
                let self_close;
                loop {
                    while j < rb.len() && is_ws(rb[j]) {
                        j += 1;
                    }
                    if j >= rb.len() {
                        return bad("unclosed token");
                    }
                    if rb[j] == b'>' {
                        self_close = false;
                        j += 1;
                        break;
                    }
                    if rb[j] == b'/' {
                        if rb.get(j + 1) != Some(&b'>') {
                            return bad("not well-formed (invalid token)");
                        }
                        self_close = true;
                        j += 2;
                        break;
                    }
                    let ns = j;
                    while j < rb.len() && !is_ws(rb[j]) && rb[j] != b'=' && rb[j] != b'>' && rb[j] != b'/' {
                        j += 1;
                    }
                    let an = &r[ns..j];
                    while j < rb.len() && is_ws(rb[j]) {
                        j += 1;
                    }
                    if rb.get(j) != Some(&b'=') || an.is_empty() {
                        return bad("not well-formed (invalid token)");
                    }
                    j += 1;
                    while j < rb.len() && is_ws(rb[j]) {
                        j += 1;
                    }
                    let q = match rb.get(j) {
                        Some(&q @ (b'"' | b'\'')) => q,
                        _ => return bad("not well-formed (invalid token)"),
                    };
                    let vs = j + 1;
                    let ve = memchr::memchr(q, &rb[vs..]).map(|x| vs + x).ok_or(()).or_else(|_| bad("unclosed token"))?;
                    let raw = &r[vs..ve];
                    if raw.contains('<') {
                        return bad("not well-formed (invalid token)");
                    }
                    if attrs.iter().any(|(k, _): &(&str, Cow<str>)| *k == an) {
                        return bad("duplicate attribute");
                    }
                    if attrs.len() >= MAX_ATRIBUTOS {
                        return bad("too many attributes");
                    }
                    attrs.push((an, decode_entities(raw, true)?));
                    j = ve + 1;
                }
                let id = nodes.len();
                nodes.push(Elem { tag, attrs, text: None, children: Vec::new() });
                match stack.last() {
                    Some(&p) => nodes[p].children.push(id),
                    None => {
                        if root.is_some() {
                            return bad("junk after document element");
                        }
                        root = Some(id);
                    }
                }
                if !self_close {
                    stack.push(id);
                }
                i += j;
                continue;
            }
            // character data
            let e = memchr::memchr(b'<', &b[i..]).map(|x| i + x).unwrap_or(b.len());
            let raw = &s[i..e];
            match stack.last() {
                Some(&top) => {
                    if nodes[top].children.is_empty() {
                        let d = decode_entities(raw, false)?;
                        match nodes[top].text.take() {
                            None => nodes[top].text = Some(d),
                            Some(prev) => {
                                let mut t = prev.into_owned();
                                t.push_str(&d);
                                nodes[top].text = Some(Cow::Owned(t));
                            }
                        }
                    } else if raw.contains('&') {
                        decode_entities(raw, false)?;
                    }
                }
                None => {
                    if !raw.bytes().all(is_ws) {
                        return bad(if root.is_some() { "junk after document element" } else { "syntax error" });
                    }
                }
            }
            i = e;
        }
        if !stack.is_empty() {
            return bad("no element found");
        }
        let root = match root {
            Some(r) => r,
            None => return bad("no element found"),
        };
        Ok(Doc { nodes, root })
    }

    #[inline]
    pub fn attr(&self, i: usize, name: &str) -> Option<&str> {
        self.nodes[i].attrs.iter().find(|(k, _)| *k == name).map(|(_, v)| v.as_ref())
    }

    /// The text, or "" when there is none.
    #[inline]
    pub fn text(&self, i: usize) -> &str {
        self.nodes[i].text.as_deref().unwrap_or("")
    }

    /// First direct child with that tag.
    pub fn find(&self, i: usize, tag: &str) -> Option<usize> {
        self.nodes[i].children.iter().copied().find(|&c| self.nodes[c].tag == tag)
    }

    /// The element itself and all descendants with that tag, document order (sin recursión:
    /// un documento muy anidado no agota la pila).
    pub fn iter_tag(&self, i: usize, tag: &str, out: &mut Vec<usize>) {
        let mut pila = vec![i];
        while let Some(n) = pila.pop() {
            if self.nodes[n].tag == tag {
                out.push(n);
            }
            pila.extend(self.nodes[n].children.iter().rev());
        }
    }
}
