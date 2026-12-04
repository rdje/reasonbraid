use quick_xml::escape::{escape, resolve_predefined_entity};
use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use time::format_description::well_known::{Rfc2822, Rfc3339};
use time::format_description::BorrowedFormatItem;
use time::macros::format_description;
use time::{Date, OffsetDateTime};

use crate::{feed_unreadable, Refusal};

#[derive(Clone, Copy)]
enum Section {
    Feed,
    Entry,
    Source,
}

#[derive(Default)]
struct TextFields {
    title: String,
    description: Option<String>,
    content: Option<String>,
}

impl TextFields {
    fn into_chunk(self) -> String {
        let mut text = self.title;
        for field in [self.description, self.content].into_iter().flatten() {
            text.push('\n');
            text.push_str(&field);
        }
        text
    }
}

pub(crate) fn read_feed(bytes: &[u8]) -> Result<(String, Vec<String>), Refusal> {
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().expand_empty_elements = true;
    loop {
        match reader.read_event().map_err(feed_unreadable)? {
            Event::Start(root) if root.name().as_ref() == b"feed" => {
                let mut entries = Vec::new();
                let fields = read_section(&mut reader, Section::Feed, &mut entries)?;
                return Ok((fields.into_chunk(), entries));
            }
            Event::Start(_) => {
                return Err(feed_unreadable(
                    "input did not begin with an opening feed tag",
                ));
            }
            Event::Eof => return Err(feed_unreadable("unexpected end of input")),
            _ => {}
        }
    }
}

fn read_section(
    reader: &mut Reader<&[u8]>,
    section: Section,
    entries: &mut Vec<String>,
) -> Result<TextFields, Refusal> {
    let mut fields = TextFields::default();
    loop {
        match reader.read_event().map_err(feed_unreadable)? {
            Event::Start(element) => match (section, element.name().as_ref()) {
                (_, b"title") => fields.title = read_text(reader, &element, false)?,
                (Section::Feed | Section::Source, b"subtitle") | (Section::Entry, b"summary") => {
                    fields.description = Some(read_text(reader, &element, false)?);
                }
                (Section::Entry, b"content") => {
                    let value = read_text(reader, &element, true)?;
                    fields.content = (!value.is_empty()).then_some(value);
                }
                (_, b"updated") | (Section::Entry, b"published") => {
                    let value = read_inner_text(reader, false)?;
                    if !value.is_empty() && !valid_date(&value) {
                        return Err(feed_unreadable(format!(
                            "timestamps must be formatted by RFC3339, rather than {value}"
                        )));
                    }
                }
                (_, b"rights") => {
                    read_text(reader, &element, false)?;
                }
                (Section::Feed, b"entry") => {
                    let entry = read_section(reader, Section::Entry, entries)?;
                    entries.push(entry.into_chunk());
                }
                (Section::Entry, b"source") => {
                    read_section(reader, Section::Source, entries)?;
                }
                _ => {
                    reader
                        .read_to_end(element.name())
                        .map_err(feed_unreadable)?;
                }
            },
            Event::End(_) => return Ok(fields),
            Event::Eof => return Err(feed_unreadable("unexpected end of input")),
            _ => {}
        }
    }
}

fn read_text(
    reader: &mut Reader<&[u8]>,
    element: &BytesStart<'_>,
    content: bool,
) -> Result<String, Refusal> {
    let mut xhtml = false;
    for attribute in element.attributes().with_checks(false).flatten() {
        if attribute.key.as_ref() == b"type" {
            let value = attribute
                .decoded_and_normalized_value(XmlVersion::default(), reader.decoder())
                .map_err(feed_unreadable)?;
            xhtml = value == "xhtml";
            if !content && !matches!(value.as_ref(), "text" | "html" | "xhtml") {
                return Err(feed_unreadable(format!(
                    "Unsupported value of attribute type: '{value}'."
                )));
            }
        }
    }
    read_inner_text(reader, xhtml)
}

fn read_inner_text(reader: &mut Reader<&[u8]>, xhtml: bool) -> Result<String, Refusal> {
    // Keep an inner self-closing element's original spelling in the chunk.
    reader.config_mut().expand_empty_elements = false;
    let mut depth = 0;
    let mut text = String::new();
    loop {
        match reader.read_event().map_err(feed_unreadable)? {
            Event::Start(tag) => {
                text.push('<');
                text.push_str(&reader.decoder().decode(&tag).map_err(feed_unreadable)?);
                text.push('>');
                depth += 1;
            }
            Event::End(_) if depth == 0 => {
                reader.config_mut().expand_empty_elements = true;
                return Ok(text);
            }
            Event::End(tag) => {
                text.push_str("</");
                text.push_str(&reader.decoder().decode(&tag).map_err(feed_unreadable)?);
                text.push('>');
                depth -= 1;
            }
            Event::Empty(tag) => {
                text.push('<');
                text.push_str(&reader.decoder().decode(&tag).map_err(feed_unreadable)?);
                text.push_str("/>");
            }
            Event::Text(value) => {
                append_text(&mut text, &value.decode().map_err(feed_unreadable)?, xhtml)
            }
            Event::CData(value) => {
                append_text(&mut text, &value.decode().map_err(feed_unreadable)?, xhtml)
            }
            Event::GeneralRef(reference) => append_reference(&mut text, &reference, xhtml)?,
            Event::Comment(comment) => {
                text.push_str("<!--");
                text.push_str(&comment.decode().map_err(feed_unreadable)?);
                text.push_str("-->");
            }
            Event::Eof => return Err(feed_unreadable("unexpected end of input")),
            _ => {}
        }
    }
}

fn append_text(output: &mut String, text: &str, xhtml: bool) {
    if xhtml {
        output.push_str(&escape(text));
    } else {
        output.push_str(text);
    }
}

fn append_reference(
    output: &mut String,
    reference: &BytesRef<'_>,
    xhtml: bool,
) -> Result<(), Refusal> {
    let name = reference.decode().map_err(feed_unreadable)?;
    if !xhtml {
        if let Some(text) = resolve_predefined_entity(&name) {
            output.push_str(text);
            return Ok(());
        }
        if let Some(character) = reference.resolve_char_ref().map_err(feed_unreadable)? {
            output.push(character);
            return Ok(());
        }
    }
    output.push('&');
    output.push_str(&name);
    output.push(';');
    Ok(())
}

const ISO_DATE: &[BorrowedFormatItem<'_>] = format_description!("[year]-[month]-[day]");
const LEGACY_DATES: &[&[BorrowedFormatItem<'_>]] = &[
    format_description!("[month repr:short case_sensitive:false] [day padding:none] [year]"),
    format_description!("[month repr:long case_sensitive:false] [day padding:none] [year]"),
    format_description!("[month repr:short case_sensitive:false] [day padding:none], [year]"),
    format_description!("[month repr:long case_sensitive:false] [day padding:none], [year]"),
    format_description!("[month padding:none]/[day padding:none]/[year]"),
    format_description!("[day padding:none].[month padding:none].[year]"),
];
const LEGACY_TIMESTAMP: &[BorrowedFormatItem<'_>] = format_description!(
    "[weekday repr:short case_sensitive:false] [month repr:short case_sensitive:false] [day padding:none] [hour]:[minute]:[second] [offset_hour sign:mandatory][offset_minute] [year]"
);

fn weekday_matches(value: &str, timestamp: OffsetDateTime) -> bool {
    const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    value
        .get(..3)
        .and_then(|name| DAYS.iter().position(|day| day.eq_ignore_ascii_case(name)))
        .is_none_or(|day| day == usize::from(timestamp.weekday().number_days_from_monday()))
}

fn valid_mail_date(value: &str) -> bool {
    OffsetDateTime::parse(value, &Rfc2822).is_ok_and(|timestamp| weekday_matches(value, timestamp))
}

fn valid_date(value: &str) -> bool {
    let value = value.trim();
    // The historical reader accepts a valid ISO calendar date at the front
    // of an incomplete timestamp. Atom emits text, so only validity matters.
    if OffsetDateTime::parse(value, &Rfc3339).is_ok()
        || value
            .get(..10)
            .is_some_and(|date| Date::parse(date, ISO_DATE).is_ok())
        || valid_mail_date(value)
    {
        return true;
    }

    let normalized = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if OffsetDateTime::parse(&normalized, LEGACY_TIMESTAMP)
        .is_ok_and(|timestamp| weekday_matches(&normalized, timestamp))
        || LEGACY_DATES
            .iter()
            .any(|format| Date::parse(&normalized, *format).is_ok())
    {
        return true;
    }

    [" +0000", ":00 +0000", ":00:00 +0000", " 00:00:00 +0000"]
        .iter()
        .any(|suffix| valid_mail_date(&format!("{normalized}{suffix}")))
}
