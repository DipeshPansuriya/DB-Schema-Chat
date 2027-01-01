//! The text of a Word document. The file is an untrusted archive: its size, number of entries, expanded size and the
//! depth of its XML are all limited, and only `word/document.xml` is ever expanded.

use std::io::{Cursor, Read};

use quick_xml::NsReader;
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::{Namespace, ResolveResult};
use zip::ZipArchive;
use zip::result::ZipError;

use crate::ImportError;
use crate::import::{refuse, too_long_description, unreadable};

const MAX_ENTRIES: usize = 2_000;
const MAX_EXPANDED: u64 = 100_000_000;
const MAX_DOCUMENT: u64 = 5_000_000;
const MAX_DEPTH: usize = 256;
/// Namespace declarations in force at once: each name is looked up through all of them.
const MAX_NAMESPACES: usize = 1_000;
/// Far above the longest description; stops nested paragraphs from multiplying the text.
const MAX_OUTPUT: usize = 1_000_000;
const WORD: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

fn not_word() -> ImportError {
    refuse("That is not a readable Word document.")
}

pub(crate) fn text(content: &[u8]) -> Result<String, ImportError> {
    let mut zip = ZipArchive::new(Cursor::new(content)).map_err(|_| unreadable())?;
    if zip.len() > MAX_ENTRIES {
        return Err(not_word());
    }
    let mut expanded = 0u64;
    for index in 0..zip.len() {
        expanded = expanded.saturating_add(zip.by_index_raw(index).map_err(|_| unreadable())?.size());
    }
    if expanded > MAX_EXPANDED {
        return Err(not_word());
    }
    let entry = match zip.by_name("word/document.xml") {
        Ok(entry) => entry,
        Err(ZipError::FileNotFound) => return Err(not_word()),
        Err(_) => return Err(unreadable()),
    };
    if entry.size() > MAX_DOCUMENT {
        return Err(not_word());
    }
    // The declared size is the file's own claim, so the read is capped as well.
    let mut xml = Vec::new();
    entry.take(MAX_DOCUMENT + 1).read_to_end(&mut xml).map_err(|_| unreadable())?;
    if xml.len() as u64 > MAX_DOCUMENT {
        return Err(not_word());
    }
    paragraphs(&xml)
}

#[derive(Clone, Copy, PartialEq)]
enum Element {
    Paragraph,
    Text,
    Other,
}

fn declarations(start: &BytesStart) -> usize {
    start.attributes().with_checks(false).flatten().filter(|a| a.key.as_ref().starts_with("xmlns")).count()
}

/// One line for each `w:p` with text, in the order the paragraphs start: the text of every `w:t` inside it.
fn paragraphs(xml: &[u8]) -> Result<String, ImportError> {
    let mut reader = NsReader::from_reader(xml);
    // The reader's own limit is lower than what real documents may need; ours is the one that counts.
    reader.resolver_mut().set_max_namespace_bindings(MAX_NAMESPACES);
    let mut lines: Vec<String> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    // each open element and the number of namespaces it declares
    let mut stack: Vec<(Element, usize)> = Vec::new();
    let mut namespaces = 0usize;
    let (mut in_text, mut total, mut elements) = (0usize, 0usize, 0usize);
    let mut buffer = Vec::new();
    loop {
        buffer.clear();
        let event = reader.read_event_into(&mut buffer).map_err(|_| unreadable())?;
        let kind = |start: &BytesStart| {
            let (namespace, local) = reader.resolver().resolve_element(start.name());
            match (namespace, local.as_ref()) {
                (ResolveResult::Bound(Namespace(WORD)), "p") => Element::Paragraph,
                (ResolveResult::Bound(Namespace(WORD)), "t") => Element::Text,
                _ => Element::Other,
            }
        };
        let piece = match event {
            Event::Start(start) => {
                if stack.len() >= MAX_DEPTH {
                    return Err(unreadable());
                }
                let element = kind(&start);
                match element {
                    Element::Paragraph => {
                        open.push(lines.len());
                        lines.push(String::new());
                    }
                    Element::Text => in_text += 1,
                    Element::Other => {}
                }
                let declared = declarations(&start);
                namespaces += declared;
                if namespaces > MAX_NAMESPACES {
                    return Err(unreadable());
                }
                stack.push((element, declared));
                elements += 1;
                continue;
            }
            Event::End(_) => {
                let (element, declared) = stack.pop().ok_or_else(unreadable)?;
                namespaces -= declared;
                match element {
                    Element::Paragraph => drop(open.pop()),
                    Element::Text => in_text -= 1,
                    Element::Other => {}
                }
                continue;
            }
            Event::Empty(_) => {
                elements += 1;
                continue;
            }
            Event::Text(text) => text.xml10_content().into_owned(),
            Event::CData(data) => data.xml10_content().into_owned(),
            Event::GeneralRef(entity) => match entity.resolve_char_ref().map_err(|_| unreadable())? {
                Some(c) => c.to_string(),
                None => match &*entity {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "quot" => "\"",
                    "apos" => "'",
                    _ => return Err(unreadable()),
                }
                .to_string(),
            },
            // Word writes no document type, and one could define entities.
            Event::DocType(_) => return Err(unreadable()),
            Event::Eof => break,
            _ => continue,
        };
        if in_text == 0 {
            continue;
        }
        for &line in &open {
            total += piece.len();
            if total > MAX_OUTPUT {
                return Err(too_long_description());
            }
            lines[line].push_str(&piece);
        }
    }
    if elements == 0 || !stack.is_empty() {
        return Err(unreadable());
    }
    lines.retain(|line| !line.is_empty());
    Ok(lines.join("\n"))
}
