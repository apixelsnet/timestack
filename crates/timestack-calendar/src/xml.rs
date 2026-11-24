//! A small XML reader for WebDAV answers: elements by local name (no
//! namespace prefixes), text, CDATA and the standard entities.

/// An element and what it holds.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Node {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub text: String,
    pub children: Vec<Node>,
}

impl Node {
    /// The first descendant (or self) with this local name.
    pub(crate) fn find(&self, name: &str) -> Option<&Self> {
        if self.name == name {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(name))
    }

    /// Every descendant with this local name, in document order.
    pub(crate) fn find_all<'a>(&'a self, name: &str, out: &mut Vec<&'a Self>) {
        for c in &self.children {
            if c.name == name {
                out.push(c);
            } else {
                c.find_all(name, out);
            }
        }
    }

    /// The value of an attribute, by local name.
    pub(crate) fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    /// The text of the first descendant with this name, trimmed.
    pub(crate) fn text_of(&self, name: &str) -> Option<String> {
        self.find(name).map(|n| n.text.trim().to_owned())
    }
}

fn local(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_owned()
}

fn attributes(tag: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = tag.split_once(char::is_whitespace).map_or("", |(_, r)| r);
    while let Some(eq) = rest.find('=') {
        let key = local(rest[..eq].trim());
        let after = rest[eq + 1..].trim_start();
        let Some(q) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else { break };
        let Some(end) = after[1..].find(q) else { break };
        out.push((key, decode(&after[1..=end])));
        rest = &after[end + 2..];
    }
    out
}

fn decode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let Some(end) = tail.find(';').filter(|e| *e < 12) else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let ent = &tail[1..end];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32)
            }
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &tail[end + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Reads a document into its root element.
pub(crate) fn parse(doc: &str) -> Option<Node> {
    let mut stack: Vec<Node> = vec![Node::default()];
    let mut rest = doc;
    while !rest.is_empty() {
        let Some(lt) = rest.find('<') else {
            if let Some(top) = stack.last_mut() {
                top.text.push_str(&decode(rest));
            }
            break;
        };
        if lt > 0
            && let Some(top) = stack.last_mut()
        {
            top.text.push_str(&decode(&rest[..lt]));
        }
        rest = &rest[lt..];
        if let Some(r) = rest.strip_prefix("<![CDATA[") {
            let end = r.find("]]>")?;
            if let Some(top) = stack.last_mut() {
                top.text.push_str(&r[..end]);
            }
            rest = &r[end + 3..];
        } else if rest.starts_with("<!--") {
            rest = &rest[rest.find("-->")? + 3..];
        } else if rest.starts_with("<?") || rest.starts_with("<!") {
            rest = &rest[rest.find('>')? + 1..];
        } else if let Some(r) = rest.strip_prefix("</") {
            let gt = r.find('>')?;
            let node = stack.pop()?;
            stack.last_mut()?.children.push(node);
            rest = &r[gt + 1..];
        } else {
            let gt = rest.find('>')?;
            let tag = &rest[1..gt];
            let empty = tag.ends_with('/');
            let tag = tag.trim_end_matches('/');
            let name = tag.split_whitespace().next().unwrap_or("");
            let node = Node { name: local(name), attrs: attributes(tag), ..Node::default() };
            if empty {
                stack.last_mut()?.children.push(node);
            } else {
                stack.push(node);
            }
            rest = &rest[gt + 1..];
        }
    }
    let mut root = stack.into_iter().next()?;
    if root.children.len() == 1 { root.children.pop() } else { Some(root) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_namespaced_tags_entities_and_cdata() {
        let doc = r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:"><d:response><d:href>/cal/a%40b/</d:href>
            <d:propstat><d:prop><c:calendar-data><![CDATA[BEGIN:VCALENDAR]]></c:calendar-data><x:displayname>Work &amp; more &#8211; x</x:displayname><d:resourcetype><d:collection/><c:calendar/></d:resourcetype></d:prop></d:propstat></d:response></d:multistatus>"#;
        let root = parse(doc).unwrap();
        assert_eq!(root.name, "multistatus", "root by local name");
        assert_eq!(root.text_of("href").as_deref(), Some("/cal/a%40b/"), "href");
        assert_eq!(root.text_of("calendar-data").as_deref(), Some("BEGIN:VCALENDAR"), "cdata");
        assert_eq!(root.text_of("displayname").as_deref(), Some("Work & more – x"), "entities");
        assert!(root.find("resourcetype").unwrap().find("calendar").is_some(), "empty child tags kept");
        let comp = parse(r#"<c:comp name="VEVENT" x='y'/>"#).unwrap();
        assert_eq!(comp.attr("name"), Some("VEVENT"), "attributes");
    }
}
