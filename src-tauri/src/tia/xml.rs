//! A small XML tree. It takes no DTD, so nothing outside the text is ever read and
//! no entity can grow, and it has limits of size and depth.

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_DEPTH: usize = 128;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Node {
    /// Without the prefix of its namespace.
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
    pub text: String,
}

impl Node {
    pub fn new(name: &str, attrs: &[(&str, &str)], children: Vec<Node>) -> Self {
        let attrs = attrs.iter().map(|(k, v)| (k.to_string(), v.to_string()));
        Self {
            name: name.into(),
            attrs: attrs.collect(),
            children,
            text: String::new(),
        }
    }

    pub fn leaf(name: &str, attrs: &[(&str, &str)], text: &str) -> Self {
        Self {
            text: text.into(),
            ..Self::new(name, attrs, Vec::new())
        }
    }

    pub fn set(&mut self, name: &str, value: &str) {
        match self.attrs.iter_mut().find(|(key, _)| key == name) {
            Some((_, old)) => *old = value.into(),
            None => self.attrs.push((name.into(), value.into())),
        }
    }

    pub fn child_mut(&mut self, name: &str) -> Option<&mut Node> {
        self.children.iter_mut().find(|n| n.name == name)
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        let found = self.attrs.iter().find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_str())
    }

    pub fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|n| n.name == name)
    }

    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |n| n.name == name)
    }

    /// Text of a value in the `AttributeList` of this object.
    pub fn property(&self, name: &str) -> &str {
        let list = self.child("AttributeList");
        list.and_then(|l| l.child(name))
            .map_or("", |n| n.text.trim())
    }

    pub fn write(&self) -> String {
        let mut out = String::new();
        self.write_to(&mut out);
        out
    }

    fn write_to(&self, out: &mut String) {
        out.push('<');
        out.push_str(&self.name);
        for (key, value) in &self.attrs {
            out.push_str(&format!(" {key}=\"{}\"", escape(value)));
        }
        if self.children.is_empty() && self.text.is_empty() {
            out.push_str(" />");
            return;
        }
        out.push('>');
        out.push_str(&escape(&self.text));
        for child in &self.children {
            child.write_to(out);
        }
        out.push_str(&format!("</{}>", self.name));
    }
}

/// Text for an element or an attribute. Control characters, which XML cannot hold,
/// are left out.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' | '\t' => out.push(c),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

fn local(name: &[u8]) -> String {
    let name = String::from_utf8_lossy(name);
    name.rsplit(':').next().unwrap_or_default().to_string()
}

fn open(start: &BytesStart) -> Result<Node, String> {
    let mut node = Node {
        name: local(start.name().as_ref()),
        ..Node::default()
    };
    for attribute in start.attributes() {
        let attribute = attribute.map_err(|e| e.to_string())?;
        let raw = String::from_utf8_lossy(&attribute.value).into_owned();
        let value = quick_xml::escape::unescape(&raw).map_err(|e| e.to_string())?;
        let key = String::from_utf8_lossy(attribute.key.as_ref()).into_owned();
        node.attrs.push((key, value.into_owned()));
    }
    Ok(node)
}

pub fn parse(text: &str) -> Result<Node, String> {
    if text.len() > MAX_BYTES {
        return Err("the file is too large".into());
    }
    let mut reader = Reader::from_str(text.trim_start_matches('\u{feff}'));
    let mut stack = vec![Node::default()];
    loop {
        let event = reader.read_event().map_err(|e| e.to_string())?;
        let done = match event {
            Event::Start(start) => {
                if stack.len() > MAX_DEPTH {
                    return Err("the file is nested too deeply".into());
                }
                stack.push(open(&start)?);
                None
            }
            Event::Empty(start) => Some(open(&start)?),
            Event::End(_) => stack.pop(),
            Event::Text(t) => {
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&String::from_utf8_lossy(&t));
                }
                None
            }
            Event::CData(t) => {
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&String::from_utf8_lossy(&t));
                }
                None
            }
            Event::GeneralRef(r) => {
                let whole = format!("&{};", String::from_utf8_lossy(&r));
                let value = quick_xml::escape::unescape(&whole).map_err(|e| e.to_string())?;
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&value);
                }
                None
            }
            Event::DocType(_) => return Err("a DTD is not allowed".into()),
            Event::Eof => break,
            Event::Decl(_) | Event::PI(_) | Event::Comment(_) => None,
        };
        if let Some(mut done) = done {
            // Line breaks between elements are no text.
            if !done.children.is_empty() && done.text.trim().is_empty() {
                done.text.clear();
            }
            let parent = stack.last_mut().ok_or("the file ends too often")?;
            parent.children.push(done);
        }
    }
    let mut top = stack.pop().filter(|_| stack.is_empty());
    let root = top.as_mut().and_then(|t| t.children.pop());
    root.ok_or_else(|| "the file is cut off".into())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_is_read_and_written() {
        let text =
            "<?xml version=\"1.0\"?>\r\n<a k=\"&quot;1&quot;\">\n <b>x &amp; y &#322;</b><c /></a>";
        let node = parse(text).unwrap();
        assert_eq!(node.attr("k"), Some("\"1\""));
        assert_eq!(node.child("b").unwrap().text, "x & y ł");
        assert_eq!(parse(&node.write()).unwrap(), node);
    }

    #[test]
    fn dtd_and_broken_files_are_refused() {
        for text in [
            "<!DOCTYPE a [<!ENTITY x SYSTEM \"file:///c:/x\">]><a>&x;</a>",
            "<a>&x;</a>",
            "<a><b></a>",
            "<a><b>",
            "",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
        let deep = "<a>".repeat(500) + &"</a>".repeat(500);
        assert!(parse(&deep).is_err());
    }
}
