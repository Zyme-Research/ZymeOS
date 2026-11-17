//! A page: an entry's Markdown cut into the blocks the window draws.
//!
//! The subset is headings, paragraphs, lists, bold, italic, inline code,
//! code blocks, links between entries and pictures. pulldown-cmark finds
//! the blocks; a paragraph or list is handed on as its own Markdown source,
//! which Slint's `StyledText` draws (bold, italic, inline code, lists and
//! links). Headings, code blocks and pictures, which `StyledText` doesn't
//! do, are blocks of their own.

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A heading, 1 to 3 (4–6 are drawn as 3), and its inline Markdown.
    Heading { level: u8, text: String },
    /// A paragraph or list as Markdown, for `StyledText`.
    Text(String),
    /// A code block's lines, drawn as they are.
    Code(String),
    /// A picture alone in its paragraph: the path as written (relative to
    /// the entry's folder) and its alt text.
    Picture { path: String, alt: String },
}

/// The page's blocks, in order.
pub fn blocks(source: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut depth = 0usize;
    // What's been seen in the open top-level block.
    let mut in_code = false;
    let mut code = String::new();
    let mut picture: Option<(String, String)> = None;
    let mut only_picture = true;
    for (event, range) in Parser::new_ext(source, Options::empty()).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                depth += 1;
                if depth == 1 {
                    in_code = matches!(tag, Tag::CodeBlock(_));
                    code.clear();
                    picture = None;
                    only_picture = true;
                } else if depth == 2 {
                    match tag {
                        Tag::Image { dest_url, .. } if picture.is_none() => {
                            picture = Some((dest_url.to_string(), String::new()));
                        }
                        _ => only_picture = false,
                    }
                }
            }
            Event::End(end) => {
                depth = depth.saturating_sub(1);
                if depth > 0 {
                    continue;
                }
                let text = source[range].trim_end();
                match (end, picture.take()) {
                    (TagEnd::Heading(level), _) => {
                        blocks.push(Block::Heading { level: level_of(level), text: heading(text) });
                    }
                    (TagEnd::CodeBlock, _) => blocks.push(Block::Code(code.trim_end_matches('\n').to_owned())),
                    (TagEnd::Paragraph, Some((path, alt))) if only_picture => blocks.push(Block::Picture { path, alt }),
                    _ => blocks.push(Block::Text(text.to_owned())),
                }
            }
            Event::Text(text) | Event::Code(text) if in_code || (depth >= 2 && picture.is_some()) => {
                if in_code {
                    code.push_str(&text);
                } else if let Some((_, alt)) = picture.as_mut() {
                    alt.push_str(&text);
                }
            }
            Event::Rule | Event::Html(_) if depth == 0 => blocks.push(Block::Text(source[range].to_owned())),
            _ => {
                if depth == 1 {
                    only_picture = false;
                }
            }
        }
    }
    blocks
}

/// The entry's title: its first heading's text, without markup.
pub fn title(source: &str) -> Option<String> {
    let mut title: Option<String> = None;
    for event in Parser::new_ext(source, Options::empty()) {
        match (event, title.as_mut()) {
            (Event::Start(Tag::Heading { .. }), None) => title = Some(String::new()),
            (Event::Text(text) | Event::Code(text), Some(title)) => title.push_str(&text),
            (Event::End(TagEnd::Heading(_)), Some(_)) => break,
            _ => {}
        }
    }
    title.map(|title| title.trim().to_owned()).filter(|title| !title.is_empty())
}

fn level_of(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        _ => 3,
    }
}

/// A heading's inline Markdown: an ATX heading without its `#`s, or a
/// Setext heading's first line.
fn heading(source: &str) -> String {
    let source = source.trim();
    if source.starts_with('#') {
        let text = source.trim_start_matches('#').trim();
        // A closing run of #s, when it's set off by a space.
        let closed = text.trim_end_matches('#');
        if closed.len() < text.len() && (closed.is_empty() || closed.ends_with(' ')) {
            return closed.trim_end().to_owned();
        }
        text.to_owned()
    } else {
        source.lines().next().unwrap_or_default().trim().to_owned()
    }
}
