use crate::protocol_client::DirectUploadAttachment;
use base64::Engine as _;
use calamine::{Data, Reader};
use flate2::read::ZlibDecoder;
use quick_xml::events::Event;
use quick_xml::Reader as XmlReader;
use std::io::{self, Cursor, Read};
use zip::ZipArchive;

const MAX_READ_BYTES: usize = 50 * 1024 * 1024;
const MAX_CHARS_PER_DOC: usize = 36_000;
const MAX_CHARS_TOTAL: usize = 60_000;
const MAX_SHEETS: usize = 20;
const MAX_SHEET_ROWS: usize = 400;
const MAX_SHEET_COLS: usize = 40;

// Office archives can be much larger when decompressed than the original
// attachment. Bound entry counts and expanded sizes independently of input size.
#[derive(Clone, Copy)]
struct OfficeArchiveLimits {
  entries: usize,
  entry_bytes: u64,
  total_bytes: u64,
}

const OFFICE_ARCHIVE_LIMITS: OfficeArchiveLimits = OfficeArchiveLimits {
  entries: 4_096,
  entry_bytes: 32 * 1024 * 1024,
  total_bytes: 128 * 1024 * 1024,
};

fn clip_with_notice(text: &str, max_chars: usize) -> String {
  let trimmed = text.trim();
  let total = trimmed.chars().count();
  if total <= max_chars {
    return trimmed.to_string();
  }
  let head: String = trimmed.chars().take(max_chars).collect();
  format!("{head}\n...（内容过长已截断，共 {total} 字符）")
}

fn file_ext_lower(name: &str) -> String {
  name
    .rsplit('.')
    .next()
    .map(|s| s.trim().to_ascii_lowercase())
    .unwrap_or_default()
}

pub fn is_document_attachment(att: &DirectUploadAttachment) -> bool {
  let mime = att.mime_type.trim().to_ascii_lowercase();
  if mime.starts_with("text/")
    || mime == "application/pdf"
    || mime == "application/json"
    || mime == "application/xml"
    || mime.contains("wordprocessingml")
    || mime.contains("spreadsheetml")
    || mime == "application/msword"
    || mime == "application/vnd.ms-excel"
  {
    return true;
  }
  matches!(
    file_ext_lower(&att.name).as_str(),
    "pdf"
      | "docx"
      | "doc"
      | "xlsx"
      | "xls"
      | "xlsb"
      | "ods"
      | "csv"
      | "tsv"
      | "txt"
      | "md"
      | "markdown"
      | "json"
      | "xml"
      | "yaml"
      | "yml"
      | "log"
      | "html"
      | "htm"
  )
}

fn load_attachment_bytes(att: &DirectUploadAttachment) -> Option<Vec<u8>> {
  let b64 = att.data_base64.trim();
  if !b64.is_empty() && b64.len() <= MAX_READ_BYTES.div_ceil(3) * 4 {
    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64) {
      if bytes.len() <= MAX_READ_BYTES {
        return Some(bytes);
      }
    }
  }
  if let Some(lp) = att
    .local_path
    .as_deref()
    .map(str::trim)
    .filter(|s| !s.is_empty())
  {
    if let Ok(meta) = std::fs::metadata(lp) {
      if meta.is_file() && meta.len() as usize <= MAX_READ_BYTES {
        if let Ok(file) = std::fs::File::open(lp) {
          let mut bytes = Vec::new();
          if file
            .take(MAX_READ_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .is_ok()
            && bytes.len() <= MAX_READ_BYTES
          {
            return Some(bytes);
          }
        }
      }
    }
  }
  None
}

fn local_name_of(raw: &str) -> &[u8] {
  raw.rsplit(':').next().unwrap_or(raw).as_bytes()
}

fn parse_docx_xml_part(xml: &[u8]) -> String {
  let mut reader = XmlReader::from_reader(xml);
  reader.config_mut().trim_text(false);
  let mut out = String::new();
  let mut in_table = false;
  let mut in_row = false;
  let mut in_cell = false;
  let mut in_text = false;
  let mut cell_buf = String::new();
  let mut row_cells: Vec<String> = Vec::new();
  let mut buf = Vec::new();

  loop {
    match reader.read_event_into(&mut buf) {
      Ok(Event::Start(ref e)) => {
        let name = e.name();
        match local_name_of(name.as_ref()) {
          b"tbl" => {
            in_table = true;
          }
          b"tr" if in_table => {
            in_row = true;
            row_cells.clear();
          }
          b"tc" if in_row => {
            in_cell = true;
            cell_buf.clear();
          }
          b"t" | b"instrText" => {
            in_text = true;
          }
          b"br" | b"cr" => {
            if in_cell {
              cell_buf.push(' ');
            } else {
              out.push('\n');
            }
          }
          b"tab" => {
            if in_cell {
              cell_buf.push('\t');
            } else {
              out.push('\t');
            }
          }
          _ => {}
        }
      }
      Ok(Event::Empty(ref e)) => {
        let name = e.name();
        match local_name_of(name.as_ref()) {
          b"br" | b"cr" => {
            if in_cell {
              cell_buf.push(' ');
            } else {
              out.push('\n');
            }
          }
          b"tab" => {
            if in_cell {
              cell_buf.push('\t');
            } else {
              out.push('\t');
            }
          }
          _ => {}
        }
      }
      Ok(Event::Text(e)) => {
        if in_text {
          let decoded = e.xml10_content();
          if in_cell {
            cell_buf.push_str(decoded.as_ref());
          } else {
            out.push_str(decoded.as_ref());
          }
        }
      }
      Ok(Event::GeneralRef(e)) => {
        // quick-xml >= 0.38 emits references separately from text. Resolve
        // only XML's predefined entities and legal XML 1.0 char references;
        // never recursively expand a named entity or load a DTD.
        let target = if in_cell { &mut cell_buf } else { &mut out };
        match e.resolve_char_ref() {
          Ok(Some(ch))
            if matches!(
              ch,
              '\u{9}' | '\u{A}' | '\u{D}' | '\u{20}'..='\u{D7FF}'
                | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}'
            ) =>
          {
            if in_text {
              target.push(ch);
            }
          }
          Ok(None) => {
            let Some(decoded) = quick_xml::escape::resolve_predefined_entity(e.as_ref()) else {
              return String::new();
            };
            if in_text {
              target.push_str(decoded);
            }
          }
          _ => return String::new(),
        }
      }
      Ok(Event::DocType(_)) => return String::new(),
      Ok(Event::CData(e)) => {
        if in_text {
          if in_cell {
            cell_buf.push_str(e.as_ref());
          } else {
            out.push_str(e.as_ref());
          }
        }
      }
      Ok(Event::End(ref e)) => {
        let name = e.name();
        match local_name_of(name.as_ref()) {
          b"t" | b"instrText" => {
            in_text = false;
          }
          b"p" => {
            if in_cell {
              if !cell_buf.is_empty() && !cell_buf.ends_with(' ') {
                cell_buf.push(' ');
              }
            } else if !out.ends_with('\n') {
              out.push('\n');
            }
          }
          b"tc" if in_row => {
            in_cell = false;
            let cleaned = cell_buf.trim().replace('|', "\\|");
            row_cells.push(cleaned);
            cell_buf.clear();
          }
          b"tr" if in_table => {
            in_row = false;
            if row_cells.iter().any(|c| !c.is_empty()) {
              out.push('|');
              for c in &row_cells {
                out.push(' ');
                out.push_str(c);
                out.push_str(" |");
              }
              out.push('\n');
            }
            row_cells.clear();
          }
          b"tbl" => {
            in_table = false;
            if !out.ends_with('\n') {
              out.push('\n');
            }
          }
          _ => {}
        }
      }
      Ok(Event::Eof) => break,
      Err(_) => return String::new(),
      _ => {}
    }
    buf.clear();
  }
  out.trim().to_string()
}

// Metadata inspection does not decompress archive entries. Never write a ZIP
// entry name to the filesystem, and reject ambiguous or non-Office paths.
fn checked_office_archive(
  bytes: &[u8],
  limits: OfficeArchiveLimits,
) -> Option<ZipArchive<Cursor<&[u8]>>> {
  if bytes.len() > MAX_READ_BYTES {
    return None;
  }
  let archive = ZipArchive::new(Cursor::new(bytes)).ok()?;
  if archive.is_empty() || archive.len() > limits.entries || archive.has_duplicate_names() {
    return None;
  }
  let mut total = 0u64;
  for i in 0..archive.len() {
    let entry = archive.by_index_data(i).ok()?;
    let name = entry.name().ok()?;
    // ZIP paths use forward slashes; reject traversal, drive names, symlinks,
    // encrypted entries, and invalid directory entries before opening content.
    if name.is_empty()
      || name.contains(['\\', ':', '\0'])
      || name.starts_with('/')
      || name.split('/').any(|p| p == ".." || p == ".")
      || entry.enclosed_name().is_none()
      || entry.is_symlink()
      || entry.encrypted()
      || (entry.is_dir() && entry.size() != 0)
      || entry.size() > limits.entry_bytes
    {
      return None;
    }
    total = total.checked_add(entry.size())?;
    if total > limits.total_bytes {
      return None;
    }
  }
  Some(archive)
}

// Check the decompressor's actual output and CRC, not just archive metadata;
// the extra byte detects an oversized result without unbounded allocation.
fn copy_office_entry<R: Read, W: io::Write>(
  reader: R,
  expected: u64,
  limit: u64,
  destination: &mut W,
) -> Option<()> {
  if expected > limit {
    return None;
  }
  let copied = io::copy(&mut reader.take(expected.checked_add(1)?), destination).ok()?;
  (copied == expected).then_some(())
}

fn verify_spreadsheet_archive(bytes: &[u8], limits: OfficeArchiveLimits) -> Option<()> {
  // Calamine opens and decompresses spreadsheet members internally, so first
  // verify each member in bounded streaming fashion without retaining content.
  let mut archive = checked_office_archive(bytes, limits)?;
  for i in 0..archive.len() {
    let entry = archive.by_index(i).ok()?;
    let expected = entry.size();
    copy_office_entry(entry, expected, limits.entry_bytes, &mut io::sink())?;
  }
  Some(())
}

fn extract_docx_text(bytes: &[u8]) -> Option<String> {
  let mut archive = checked_office_archive(bytes, OFFICE_ARCHIVE_LIMITS)?;
  let mut part_names: Vec<String> = Vec::new();
  for i in 0..archive.len() {
    let entry = archive.by_index_data(i).ok()?;
    let n = entry.name().ok()?.into_owned();
    if n == "word/document.xml"
      || (n.starts_with("word/header") && n.ends_with(".xml"))
      || (n.starts_with("word/footer") && n.ends_with(".xml"))
      || n == "word/footnotes.xml"
      || n == "word/endnotes.xml"
    {
      part_names.push(n);
    }
  }
  part_names.sort_by_key(|n| {
    if n == "word/document.xml" {
      (1, n.clone())
    } else if n.starts_with("word/header") {
      (0, n.clone())
    } else {
      (2, n.clone())
    }
  });
  let mut sections = Vec::new();
  for name in part_names {
    let entry = archive.by_name(&name).ok()?;
    let expected = entry.size();
    let mut xml_bytes = Vec::new();
    copy_office_entry(
      entry,
      expected,
      OFFICE_ARCHIVE_LIMITS.entry_bytes,
      &mut xml_bytes,
    )?;
    let part = parse_docx_xml_part(&xml_bytes);
    if !part.is_empty() {
      sections.push(part);
    }
  }
  if sections.is_empty() {
    None
  } else {
    Some(sections.join("\n\n"))
  }
}

fn extract_doc_legacy_text(bytes: &[u8], _att: &DirectUploadAttachment) -> Option<String> {
  #[cfg(target_os = "macos")]
  {
    if let Some(lp) = _att
      .local_path
      .as_deref()
      .map(str::trim)
      .filter(|s| !s.is_empty())
    {
      if let Ok(out) = std::process::Command::new("/usr/bin/textutil")
        .args(["-convert", "txt", "-stdout", lp])
        .output()
      {
        if out.status.success() {
          let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
          if !s.is_empty() {
            return Some(s);
          }
        }
      }
    }
  }
  // Fallback for OLE2 `.doc`: scan UTF-16LE runs for readable paragraphs
  let mut best_runs: Vec<String> = Vec::new();
  let mut current = String::new();
  let mut i = 0usize;
  while i + 1 < bytes.len() {
    let code = u16::from_le_bytes([bytes[i], bytes[i + 1]]);
    i += 2;
    let ch = char::from_u32(u32::from(code));
    let keep = ch.is_some_and(|c| {
      matches!(c, '\r' | '\n' | '\t' | ' ')
        || ('\u{0021}'..='\u{007E}').contains(&c)
        || ('\u{4E00}'..='\u{9FFF}').contains(&c)
        || ('\u{3000}'..='\u{303F}').contains(&c)
        || ('\u{FF01}'..='\u{FF5E}').contains(&c)
    });
    if let Some(c) = ch.filter(|_| keep) {
      if c == '\r' {
        current.push('\n');
      } else {
        current.push(c);
      }
    } else {
      let trimmed = current.trim();
      if trimmed.chars().count() >= 6
        && trimmed
          .chars()
          .any(|c| c.is_alphanumeric() || ('\u{4E00}'..='\u{9FFF}').contains(&c))
        && !trimmed.contains("Microsoft Word")
        && !trimmed.contains("Root Entry")
      {
        best_runs.push(trimmed.to_string());
      }
      current.clear();
    }
  }
  let trimmed = current.trim();
  if trimmed.chars().count() >= 6 {
    best_runs.push(trimmed.to_string());
  }
  if best_runs.is_empty() {
    None
  } else {
    Some(best_runs.join("\n"))
  }
}

fn format_excel_cell(cell: &Data) -> String {
  match cell {
    Data::Empty => String::new(),
    Data::String(s) => s.trim().replace(['\r', '\n'], " ").replace('|', "\\|"),
    Data::Float(f) => {
      if (f - f.round()).abs() < 1e-9 && f.abs() < 1e15 {
        format!("{}", *f as i64)
      } else {
        format!("{f}")
      }
    }
    Data::Int(v) => v.to_string(),
    Data::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
    Data::DateTime(dt) => format!("{dt}"),
    Data::DateTimeIso(s) | Data::DurationIso(s) => s.trim().to_string(),
    Data::Error(e) => format!("#{e:?}"),
  }
}

fn extract_excel_text(bytes: &[u8]) -> Option<String> {
  // Legacy XLS is a compound document rather than ZIP. All ZIP-backed
  // spreadsheets must pass the same archive limits before Calamine parses.
  if !bytes.starts_with(b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1") {
    verify_spreadsheet_archive(bytes, OFFICE_ARCHIVE_LIMITS)?;
  }
  let cursor = Cursor::new(bytes);
  let mut wb = calamine::open_workbook_auto_from_rs(cursor).ok()?;
  let names = wb.sheet_names();
  if names.is_empty() {
    return None;
  }
  let mut parts = Vec::new();
  for name in names.into_iter().take(MAX_SHEETS) {
    let Ok(range) = wb.worksheet_range(&name) else {
      continue;
    };
    let (total_rows, total_cols) = range.get_size();
    if total_rows == 0 || total_cols == 0 {
      continue;
    }
    let mut lines = Vec::new();
    for (r_idx, row) in range.rows().take(MAX_SHEET_ROWS).enumerate() {
      let cells: Vec<String> = row
        .iter()
        .take(MAX_SHEET_COLS)
        .map(format_excel_cell)
        .collect();
      if cells.iter().all(|c| c.is_empty()) {
        continue;
      }
      let mut line = String::from("|");
      for c in &cells {
        line.push(' ');
        line.push_str(c);
        line.push_str(" |");
      }
      lines.push(line);
      if r_idx == 0 {
        let mut sep = String::from("|");
        for _ in 0..cells.len() {
          sep.push_str(" --- |");
        }
        lines.push(sep);
      }
    }
    if lines.is_empty() {
      continue;
    }
    let mut section = format!("### Sheet: {name}\n{}", lines.join("\n"));
    if total_rows > MAX_SHEET_ROWS || total_cols > MAX_SHEET_COLS {
      section.push_str(&format!(
        "\n...（工作表共 {total_rows} 行 × {total_cols} 列，已展示前 {MAX_SHEET_ROWS} 行、{MAX_SHEET_COLS} 列）"
      ));
    }
    parts.push(section);
  }
  if parts.is_empty() {
    None
  } else {
    Some(parts.join("\n\n"))
  }
}

fn decode_plain_text(bytes: &[u8]) -> Option<String> {
  if bytes.is_empty() {
    return None;
  }
  if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
    return std::str::from_utf8(&bytes[3..])
      .ok()
      .map(|s| s.trim().to_string())
      .filter(|s| !s.is_empty());
  }
  if bytes.starts_with(&[0xFF, 0xFE]) && bytes.len() >= 4 {
    let units: Vec<u16> = bytes[2..]
      .as_chunks::<2>()
      .0
      .iter()
      .copied()
      .map(u16::from_le_bytes)
      .collect();
    let s = String::from_utf16_lossy(&units).trim().to_string();
    return if s.is_empty() { None } else { Some(s) };
  }
  if bytes.starts_with(&[0xFE, 0xFF]) && bytes.len() >= 4 {
    let units: Vec<u16> = bytes[2..]
      .as_chunks::<2>()
      .0
      .iter()
      .copied()
      .map(u16::from_be_bytes)
      .collect();
    let s = String::from_utf16_lossy(&units).trim().to_string();
    return if s.is_empty() { None } else { Some(s) };
  }
  if !bytes.contains(&0) {
    return std::str::from_utf8(bytes)
      .ok()
      .map(|s| s.trim().to_string())
      .filter(|s| !s.is_empty());
  }
  None
}

fn find_bytes(haystack: &[u8], needle: &[u8], start: usize) -> Option<usize> {
  if needle.is_empty() || start + needle.len() > haystack.len() {
    return None;
  }
  haystack[start..]
    .windows(needle.len())
    .position(|w| w == needle)
    .map(|p| start + p)
}

fn decode_pdf_bytes_chunk(chunk: &[u8], out: &mut Vec<String>) {
  let mut i = 0usize;
  let mut cur = String::new();
  while i < chunk.len() {
    if chunk[i] == b'(' {
      i += 1;
      let mut depth = 1usize;
      let mut raw = Vec::new();
      while i < chunk.len() && depth > 0 {
        let b = chunk[i];
        i += 1;
        if b == b'\\' && i < chunk.len() {
          let esc = chunk[i];
          i += 1;
          match esc {
            b'n' => raw.push(b'\n'),
            b'r' => raw.push(b'\r'),
            b't' => raw.push(b'\t'),
            b'(' | b')' | b'\\' => raw.push(esc),
            b'0'..=b'7' => {
              let mut val = esc - b'0';
              for _ in 0..2 {
                if i < chunk.len() && (b'0'..=b'7').contains(&chunk[i]) {
                  val = val.wrapping_mul(8).wrapping_add(chunk[i] - b'0');
                  i += 1;
                } else {
                  break;
                }
              }
              raw.push(val);
            }
            _ => raw.push(esc),
          }
        } else if b == b'(' {
          depth += 1;
          raw.push(b);
        } else if b == b')' {
          depth -= 1;
          if depth > 0 {
            raw.push(b);
          }
        } else {
          raw.push(b);
        }
      }
      let txt = if raw.starts_with(&[0xFE, 0xFF]) && raw.len() >= 4 {
        let units: Vec<u16> = raw[2..]
          .as_chunks::<2>()
          .0
          .iter()
          .copied()
          .map(u16::from_be_bytes)
          .collect();
        String::from_utf16_lossy(&units)
      } else {
        String::from_utf8_lossy(&raw).into_owned()
      };
      if txt.chars().any(|c| !c.is_control() && !c.is_whitespace()) {
        cur.push_str(&txt);
      }
    } else if chunk[i] == b'<' && (i + 1 >= chunk.len() || chunk[i + 1] != b'<') {
      if let Some(end_rel) = chunk[i + 1..].iter().position(|&b| b == b'>') {
        let hex_slice = &chunk[i + 1..i + 1 + end_rel];
        let hex_bytes: Vec<u8> = hex_slice
          .iter()
          .copied()
          .filter(|b| b.is_ascii_hexdigit())
          .collect();
        if hex_bytes.len() >= 4 && hex_bytes.len() % 2 == 0 {
          let mut raw = Vec::with_capacity(hex_bytes.len() / 2);
          for pair in hex_bytes.as_chunks::<2>().0.iter() {
            if let Ok(s) = std::str::from_utf8(pair) {
              if let Ok(v) = u8::from_str_radix(s, 16) {
                raw.push(v);
              }
            }
          }
          let txt =
            if raw.starts_with(&[0xFE, 0xFF]) || (raw.len() % 2 == 0 && raw.first() == Some(&0)) {
              let body = if raw.starts_with(&[0xFE, 0xFF]) {
                &raw[2..]
              } else {
                &raw[..]
              };
              let units: Vec<u16> = body
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_be_bytes)
                .collect();
              String::from_utf16_lossy(&units)
            } else {
              String::from_utf8_lossy(&raw).into_owned()
            };
          if txt
            .chars()
            .any(|c| c.is_alphanumeric() || ('\u{4E00}'..='\u{9FFF}').contains(&c))
          {
            cur.push_str(&txt);
          }
        }
        i += 2 + end_rel;
      } else {
        i += 1;
      }
    } else {
      if (chunk[i..].starts_with(b"Tj")
        || chunk[i..].starts_with(b"TJ")
        || chunk[i..].starts_with(b"T*"))
        && !cur.trim().is_empty()
      {
        out.push(cur.trim().to_string());
        cur.clear();
      }
      i += 1;
    }
  }
  if !cur.trim().is_empty() {
    out.push(cur.trim().to_string());
  }
}

fn extract_pdf_fallback_text(bytes: &[u8]) -> Option<String> {
  if !bytes.starts_with(b"%PDF") && !bytes.windows(5).take(1024).any(|w| w == b"%PDF-") {
    return None;
  }
  let mut parts: Vec<String> = Vec::new();
  let mut pos = 0usize;
  while let Some(stream_idx) = find_bytes(bytes, b"stream", pos) {
    let after = stream_idx + 6;
    let content_start = if bytes[after..].starts_with(b"\r\n") {
      after + 2
    } else if bytes[after..].starts_with(b"\n") || bytes[after..].starts_with(b"\r") {
      after + 1
    } else {
      pos = after;
      continue;
    };
    let Some(end_idx) = find_bytes(bytes, b"endstream", content_start) else {
      break;
    };
    let raw_stream = &bytes[content_start..end_idx];
    let mut inflated = Vec::new();
    let decoded = if ZlibDecoder::new(raw_stream)
      .read_to_end(&mut inflated)
      .is_ok()
      && !inflated.is_empty()
    {
      &inflated[..]
    } else {
      raw_stream
    };
    if decoded
      .windows(2)
      .any(|w| w == b"Tj" || w == b"TJ" || w == b"BT")
    {
      decode_pdf_bytes_chunk(decoded, &mut parts);
      if parts.iter().map(String::len).sum::<usize>() > MAX_CHARS_PER_DOC * 2 {
        break;
      }
    }
    pos = end_idx + 9;
  }
  let joined = parts.join("\n").trim().to_string();
  if joined.is_empty() {
    None
  } else {
    Some(joined)
  }
}

pub fn sniff_mime_from_bytes(bytes: &[u8]) -> Option<&'static str> {
  if bytes.is_empty() {
    return None;
  }
  if bytes.starts_with(b"%PDF-") || bytes.windows(5).take(1024).any(|w| w == b"%PDF-") {
    return Some("application/pdf");
  }
  if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
    return Some("image/png");
  }
  if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
    return Some("image/jpeg");
  }
  if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
    return Some("image/gif");
  }
  if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
    return Some("image/webp");
  }
  if bytes.len() >= 14 && &bytes[0..2] == b"BM" && bytes[6..10] == [0, 0, 0, 0] {
    return Some("image/bmp");
  }
  if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
    return Some("audio/wav");
  }
  if bytes.starts_with(b"ID3")
    || (bytes.len() >= 2 && bytes[0] == 0xFF && matches!(bytes[1] & 0xE6, 0xE2 | 0xE4 | 0xE6))
  {
    return Some("audio/mpeg");
  }
  if bytes.starts_with(b"OggS") {
    return Some("audio/ogg");
  }
  if bytes.starts_with(b"fLaC") {
    return Some("audio/flac");
  }
  if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
    return match &bytes[8..12] {
      b"M4A " | b"M4B " => Some("audio/mp4"),
      b"avif" | b"avis" => Some("image/avif"),
      b"heic" | b"heix" | b"mif1" => Some("image/heic"),
      _ => Some("video/mp4"),
    };
  }
  if bytes.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
    return Some("video/webm");
  }
  if bytes.starts_with(b"PK\x03\x04") {
    if let Some(archive) = checked_office_archive(bytes, OFFICE_ARCHIVE_LIMITS) {
      let mut docx = false;
      let mut xlsx = false;
      let mut ods = false;
      for name in archive.file_names().flatten() {
        docx |= name == "word/document.xml";
        xlsx |= name == "xl/workbook.xml" || name == "xl/workbook.bin";
        ods |= name == "content.xml";
      }
      if docx {
        return Some("application/vnd.openxmlformats-officedocument.wordprocessingml.document");
      }
      if xlsx {
        return Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet");
      }
      if ods {
        return Some("application/vnd.oasis.opendocument.spreadsheet");
      }
    }
    return Some("application/zip");
  }
  let head_len = bytes.len().min(512);
  let head_str = match std::str::from_utf8(&bytes[..head_len]) {
    Ok(s) => Some(s),
    Err(e) => std::str::from_utf8(&bytes[..e.valid_up_to()]).ok(),
  };
  if let Some(s) = head_str {
    let low = s
      .trim_start_matches('\u{feff}')
      .trim_start()
      .to_ascii_lowercase();
    if low.starts_with("<svg") || (low.starts_with("<?xml") && low.contains("<svg")) {
      return Some("image/svg+xml");
    }
  }
  if (bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]))
    && decode_plain_text(bytes).is_some()
  {
    return Some("text/plain");
  }
  let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
  if !body.contains(&0)
    && !body
      .iter()
      .take(8192)
      .any(|&b| b < 0x20 && !matches!(b, b'\t' | b'\n' | b'\r' | 0x0C))
  {
    if let Ok(text) = std::str::from_utf8(body) {
      if !text.trim().is_empty() {
        return Some("text/plain");
      }
    }
  }
  None
}

pub fn extract_attachment_text(att: &DirectUploadAttachment) -> Option<String> {
  if let Some(pre) = att
    .extracted_text
    .as_deref()
    .map(str::trim)
    .filter(|s| !s.is_empty())
  {
    return Some(clip_with_notice(pre, MAX_CHARS_PER_DOC));
  }
  let bytes = load_attachment_bytes(att)?;
  let sniffed = sniff_mime_from_bytes(&bytes);
  if matches!(
    sniffed,
    Some(m)
      if (m.starts_with("image/") && m != "image/svg+xml")
        || m.starts_with("audio/")
        || m.starts_with("video/")
        || m == "application/zip"
  ) {
    return None;
  }
  let ext = file_ext_lower(&att.name);
  let mime = att.mime_type.trim().to_ascii_lowercase();
  let raw = if ext == "docx"
    || mime.contains("wordprocessingml")
    || sniffed == Some("application/vnd.openxmlformats-officedocument.wordprocessingml.document")
  {
    extract_docx_text(&bytes)
  } else if ext == "doc" || mime == "application/msword" {
    extract_doc_legacy_text(&bytes, att)
  } else if matches!(ext.as_str(), "xlsx" | "xls" | "xlsb" | "ods")
    || mime.contains("spreadsheetml")
    || mime == "application/vnd.ms-excel"
    || matches!(
      sniffed,
      Some(
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
          | "application/vnd.oasis.opendocument.spreadsheet"
      )
    )
  {
    extract_excel_text(&bytes)
  } else if sniffed == Some("application/pdf") {
    extract_pdf_fallback_text(&bytes)
  } else if matches!(sniffed, Some("text/plain" | "image/svg+xml")) || is_document_attachment(att) {
    decode_plain_text(&bytes)
  } else {
    None
  }?;
  Some(clip_with_notice(&raw, MAX_CHARS_PER_DOC))
}

pub fn format_extracted_documents_block(attachments: &[DirectUploadAttachment]) -> Option<String> {
  let mut sections: Vec<String> = Vec::new();
  let mut remaining = MAX_CHARS_TOTAL;
  for att in attachments {
    let mime = att.mime_type.trim().to_ascii_lowercase();
    if mime.starts_with("image/") || mime.starts_with("audio/") || mime.starts_with("video/") {
      continue;
    }
    let is_doc = is_document_attachment(att)
      || att
        .extracted_text
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());
    if !is_doc {
      continue;
    }
    if let Some(text) = extract_attachment_text(att) {
      let clipped = clip_with_notice(&text, remaining.min(MAX_CHARS_PER_DOC));
      remaining = remaining.saturating_sub(clipped.chars().count());
      sections.push(format!("[附件文档内容: {}]\n{}", att.name, clipped));
      if remaining == 0 {
        break;
      }
    } else if file_ext_lower(&att.name) == "pdf" || mime == "application/pdf" {
      sections.push(format!(
        "[附件文档: {}]\n（未能提取到可选中文本，可能为扫描图片版 PDF 或受密码保护）",
        att.name
      ));
    }
  }
  if sections.is_empty() {
    None
  } else {
    Some(sections.join("\n\n"))
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::io::Write;
  use zip::write::SimpleFileOptions;

  fn build_zip_bytes(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    {
      let mut writer = zip::ZipWriter::new(&mut cursor);
      let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
      for (name, content) in entries {
        writer.start_file(*name, opts).expect("start zip entry");
        writer
          .write_all(content.as_bytes())
          .expect("write zip entry");
      }
      writer.finish().expect("finish zip");
    }
    cursor.into_inner()
  }

  #[test]
  fn office_archive_layout_and_expansion_limits() {
    // Small, ordinary fixtures exercise each bound without generating a large
    // or maliciously encoded archive.
    let limits = OfficeArchiveLimits {
      entries: 2,
      entry_bytes: 16,
      total_bytes: 24,
    };
    let valid = build_zip_bytes(&[("word/document.xml", "1234"), ("word/footer.xml", "5678")]);
    assert!(checked_office_archive(&valid, limits).is_some());
    assert!(verify_spreadsheet_archive(&valid, limits).is_some());

    let over_entry = build_zip_bytes(&[("word/document.xml", "123456789123456789")]);
    assert!(checked_office_archive(&over_entry, limits).is_none());
    let over_total = build_zip_bytes(&[("a.xml", "1234567890123"), ("b.xml", "1234567890123")]);
    assert!(checked_office_archive(&over_total, limits).is_none());
    let over_count = build_zip_bytes(&[("a", ""), ("b", ""), ("c", "")]);
    assert!(checked_office_archive(&over_count, limits).is_none());

    let mut output = Vec::new();
    assert!(copy_office_entry(Cursor::new(b"1234"), 4, 16, &mut output).is_some());
    assert_eq!(output, b"1234");
    let mut output = Vec::new();
    assert!(copy_office_entry(Cursor::new(b"123456"), 4, 16, &mut output).is_none());
    assert_eq!(output.len(), 5);
    assert!(copy_office_entry(Cursor::new(b"12"), 4, 16, &mut io::sink()).is_none());
  }

  #[test]
  fn office_rejects_invalid_archive_layout_without_extracting_files() {
    let bad_path = build_zip_bytes(&[("word/../fixture.xml", "fictional")]);
    assert!(checked_office_archive(&bad_path, OFFICE_ARCHIVE_LIMITS).is_none());
    let valid = build_zip_bytes(&[("word/document.xml", "<w:p><w:t>測試</w:t></w:p>")]);
    assert_eq!(extract_docx_text(&valid).as_deref(), Some("測試"));
    let mut truncated = valid;
    truncated.truncate(truncated.len() - 12);
    assert!(checked_office_archive(&truncated, OFFICE_ARCHIVE_LIMITS).is_none());
  }

  #[test]
  fn office_detects_corrupted_stored_entry() {
    let xml = "<w:p><w:t>fictional CRC fixture</w:t></w:p>";
    let mut cursor = Cursor::new(Vec::new());
    {
      let mut writer = zip::ZipWriter::new(&mut cursor);
      let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
      writer.start_file("word/document.xml", opts).unwrap();
      writer.write_all(xml.as_bytes()).unwrap();
      writer.finish().unwrap();
    }
    let mut bytes = cursor.into_inner();
    assert!(verify_spreadsheet_archive(&bytes, OFFICE_ARCHIVE_LIMITS).is_some());
    // Ordinary file corruption, not an exploit: flip a byte in stored content.
    let start = bytes
      .windows(xml.len())
      .position(|w| w == xml.as_bytes())
      .unwrap();
    bytes[start + 10] ^= 1;
    assert!(verify_spreadsheet_archive(&bytes, OFFICE_ARCHIVE_LIMITS).is_none());
    assert!(extract_docx_text(&bytes).is_none());
  }

  #[test]
  fn extracts_ods_sheet_and_cells() {
    let content = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0">
  <office:body><office:spreadsheet>
    <table:table table:name="測試">
      <table:table-row>
        <table:table-cell office:value-type="string"><text:p>臺灣</text:p></table:table-cell>
        <table:table-cell office:value-type="float" office:value="42"><text:p>42</text:p></table:table-cell>
      </table:table-row>
    </table:table>
  </office:spreadsheet></office:body>
</office:document-content>"#;
    let bytes = build_zip_bytes(&[
      ("mimetype", "application/vnd.oasis.opendocument.spreadsheet"),
      (
        "META-INF/manifest.xml",
        r#"<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0"><manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.spreadsheet"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/></manifest:manifest>"#,
      ),
      ("content.xml", content),
    ]);
    let extracted = extract_excel_text(&bytes).expect("extract ods");
    assert!(extracted.contains("### Sheet: 測試"));
    assert!(extracted.contains("| 臺灣 | 42 |"));
  }

  #[test]
  fn xml_entities_and_cdata() {
    let xml = "<w:p><w:t>臺灣 &amp; &lt; &gt; &quot; &apos; &#x1F600; &#65; <![CDATA[<&]]> &amp;amp;</w:t></w:p>";
    assert_eq!(
      parse_docx_xml_part(xml.as_bytes()),
      "臺灣 & < > \" ' 😀 A <& &amp;"
    );
    assert_eq!(
      parse_docx_xml_part(
        b"<w:tbl><w:tr><w:tc><w:p><w:t>A &amp; B</w:t></w:p></w:tc></w:tr></w:tbl>"
      ),
      "| A & B |"
    );
  }

  #[test]
  fn xml_rejects_dtd_unknown_entities_and_illegal_characters() {
    for xml in [
      "<w:p><w:t>prefix &unknown;</w:t></w:p>",
      "<w:p>&unknown;<w:t>known</w:t></w:p>",
      "<!DOCTYPE doc [<!ENTITY bad 'x'>]><w:p><w:t>&bad;</w:t></w:p>",
      "<!DOCTYPE doc SYSTEM 'https://invalid.example/never-request'><w:p><w:t>known</w:t></w:p>",
      "<w:p><w:t>prefix &#1;</w:t></w:p>",
      "<w:p><w:t>prefix &#x0;</w:t></w:p>",
      "<w:p><w:t>prefix &amp</w:t></w:p>",
      "<w:p><w:t>prefix</w:p></w:t>",
    ] {
      assert_eq!(parse_docx_xml_part(xml.as_bytes()), "", "fixture: {xml}");
    }
  }

  #[test]
  fn extracts_docx_paragraphs_and_tables() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p><w:r><w:t>第一段正文</w:t></w:r></w:p>
    <w:tbl>
      <w:tr>
        <w:tc><w:p><w:r><w:t>字段A</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>数值B</w:t></w:r></w:p></w:tc>
      </w:tr>
      <w:tr>
        <w:tc><w:p><w:r><w:t>项目1</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>100</w:t></w:r></w:p></w:tc>
      </w:tr>
    </w:tbl>
  </w:body>
</w:document>"#;
    let bytes = build_zip_bytes(&[("word/document.xml", xml)]);
    let att = DirectUploadAttachment {
      name: "demo.docx".to_string(),
      mime_type: "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        .to_string(),
      data_base64: base64::engine::general_purpose::STANDARD.encode(&bytes),
      size: bytes.len(),
      local_path: None,
      extracted_text: None,
    };
    let extracted = extract_attachment_text(&att).expect("extract docx");
    assert!(extracted.contains("第一段正文"));
    assert!(extracted.contains("| 字段A | 数值B |"));
    assert!(extracted.contains("| 项目1 | 100 |"));
  }

  #[test]
  fn extracts_xlsx_sheet_and_cells() {
    let content_types = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
  <Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/>
</Types>"#;
    let root_rels = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;
    let workbook = r#"<?xml version="1.0" encoding="UTF-8"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets><sheet name="销售表" sheetId="1" r:id="rId1"/></sheets>
</workbook>"#;
    let wb_rels = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings" Target="sharedStrings.xml"/>
</Relationships>"#;
    let shared_strings = r#"<?xml version="1.0" encoding="UTF-8"?>
<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="2" uniqueCount="2">
  <si><t>产品</t></si>
  <si><t>销量</t></si>
</sst>"#;
    let sheet1 = r#"<?xml version="1.0" encoding="UTF-8"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <sheetData>
    <row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row>
    <row r="2"><c r="A2" t="inlineStr"><is><t>叠号</t></is></c><c r="B2"><v>42</v></c></row>
  </sheetData>
</worksheet>"#;
    let bytes = build_zip_bytes(&[
      ("[Content_Types].xml", content_types),
      ("_rels/.rels", root_rels),
      ("xl/workbook.xml", workbook),
      ("xl/_rels/workbook.xml.rels", wb_rels),
      ("xl/sharedStrings.xml", shared_strings),
      ("xl/worksheets/sheet1.xml", sheet1),
    ]);
    let att = DirectUploadAttachment {
      name: "sales.xlsx".to_string(),
      mime_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet".to_string(),
      data_base64: base64::engine::general_purpose::STANDARD.encode(&bytes),
      size: bytes.len(),
      local_path: None,
      extracted_text: None,
    };
    let extracted = extract_attachment_text(&att).expect("extract xlsx");
    assert!(extracted.contains("### Sheet: 销售表"));
    assert!(extracted.contains("| 产品 | 销量 |"));
    assert!(extracted.contains("| 叠号 | 42 |"));
  }

  #[test]
  fn prefers_pre_extracted_text_and_clips_long_docs() {
    let long_txt = "字".repeat(MAX_CHARS_PER_DOC + 50);
    let att = DirectUploadAttachment {
      name: "report.pdf".to_string(),
      mime_type: "application/pdf".to_string(),
      data_base64: String::new(),
      size: 1200,
      local_path: None,
      extracted_text: Some(long_txt),
    };
    let res = extract_attachment_text(&att).expect("prefer extracted_text");
    assert!(res.contains("内容过长已截断"));
  }

  #[test]
  fn sniffs_real_mime_and_extracts_octet_stream_markdown() {
    assert_eq!(
      sniff_mime_from_bytes(b"\x89PNG\r\n\x1a\nxxxx"),
      Some("image/png")
    );
    assert_eq!(
      sniff_mime_from_bytes(&[0xFF, 0xD8, 0xFF, 0xE0]),
      Some("image/jpeg")
    );
    assert_eq!(
      sniff_mime_from_bytes(b"RIFF\x00\x00\x00\x00WEBP"),
      Some("image/webp")
    );
    assert_eq!(
      sniff_mime_from_bytes(b"%PDF-1.7\n"),
      Some("application/pdf")
    );
    assert_eq!(
      sniff_mime_from_bytes(b"ID3\x03\x00\x00"),
      Some("audio/mpeg")
    );
    assert_eq!(
      sniff_mime_from_bytes(b"\x00\x00\x00\x18ftypisom"),
      Some("video/mp4")
    );
    assert_eq!(
      sniff_mime_from_bytes(b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>"),
      Some("image/svg+xml")
    );
    assert_eq!(
      sniff_mime_from_bytes("# 标题\n正文内容".as_bytes()),
      Some("text/plain")
    );
    assert_eq!(sniff_mime_from_bytes(&[0x00, 0x01, 0x02, 0xFF]), None);

    let md = "# 报告\n真实内容".as_bytes();
    let att = DirectUploadAttachment {
      name: "artifact".to_string(),
      mime_type: "application/octet-stream".to_string(),
      data_base64: base64::engine::general_purpose::STANDARD.encode(md),
      size: md.len(),
      local_path: None,
      extracted_text: None,
    };
    assert_eq!(
      extract_attachment_text(&att).as_deref(),
      Some("# 报告\n真实内容")
    );
  }
}
