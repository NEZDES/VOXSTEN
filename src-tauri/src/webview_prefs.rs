//! Read-only parser for WebView2 Local Storage LevelDB (`*.log` and `*.ldb`).
//!
//! Only the four allowlisted keys under origin `_http://tauri.localhost\x00` are
//! extracted. Never modifies or deletes any files in `EBWebView/`.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

const ORIGIN_PREFIX: &[u8] = b"_http://tauri.localhost\x00";

pub const KEY_THEME: &str = "theme";
pub const KEY_ARCHIVE_FORMAT: &str = "gigaam.archive-format";
pub const KEY_LAST_CAPTURE_APP: &str = "gigaam-last-capture-app";
pub const KEY_SUMMARY_PROMPT: &str = "gigaam-summary-prompt";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MigratedWebviewPrefs {
    pub theme: Option<String>,
    pub archive_format: Option<String>,
    pub last_capture_app: Option<String>,
    pub summary_prompt: Option<String>,
}

impl MigratedWebviewPrefs {
    pub fn is_empty(&self) -> bool {
        self.theme.is_none()
            && self.archive_format.is_none()
            && self.last_capture_app.is_none()
            && self.summary_prompt.is_none()
    }
}

/// Scans `<local_data_dir>/EBWebView/Default/Local Storage/leveldb/*.ldb` and `*.log`
/// in read-only mode. Missing directories or corrupt files return `Default::default()`.
pub fn read_webview_prefs(local_data_dir: &Path) -> MigratedWebviewPrefs {
    let leveldb_dir = local_data_dir
        .join("EBWebView")
        .join("Default")
        .join("Local Storage")
        .join("leveldb");
    read_webview_prefs_from_leveldb_dir(&leveldb_dir)
}

pub fn read_webview_prefs_from_leveldb_dir(leveldb_dir: &Path) -> MigratedWebviewPrefs {
    let Ok(entries) = fs::read_dir(leveldb_dir) else {
        return MigratedWebviewPrefs::default();
    };

    let mut ldb_files: Vec<(u64, PathBuf)> = Vec::new();
    let mut log_files: Vec<(u64, PathBuf)> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
            continue;
        };
        let file_num = path
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        if ext.eq_ignore_ascii_case("ldb") {
            ldb_files.push((file_num, path));
        } else if ext.eq_ignore_ascii_case("log") {
            log_files.push((file_num, path));
        }
    }

    ldb_files.sort_by_key(|(n, _)| *n);
    log_files.sort_by_key(|(n, _)| *n);

    // Map from allowlisted key -> (seq_num, Option<raw_value>)
    // Older SSTables first, then newer SSTables, then WAL logs (newest mutations).
    let mut resolved: BTreeMap<&'static str, (u64, Option<String>)> = BTreeMap::new();
    let mut fallback_seq: u64 = 1;

    for (_, path) in ldb_files {
        if let Ok(bytes) = fs::read(&path) {
            parse_ldb_bytes(&bytes, &mut resolved, &mut fallback_seq);
        }
    }

    for (_, path) in log_files {
        if let Ok(bytes) = fs::read(&path) {
            parse_log_bytes(&bytes, &mut resolved, &mut fallback_seq);
        }
    }

    let mut prefs = MigratedWebviewPrefs::default();
    if let Some((_, Some(val))) = resolved.get(KEY_THEME) {
        if is_valid_theme(val) {
            prefs.theme = Some(val.clone());
        }
    }
    if let Some((_, Some(val))) = resolved.get(KEY_ARCHIVE_FORMAT) {
        if is_valid_archive_format(val) {
            prefs.archive_format = Some(val.clone());
        }
    }
    if let Some((_, Some(val))) = resolved.get(KEY_LAST_CAPTURE_APP) {
        if is_valid_capture_app(val) {
            prefs.last_capture_app = Some(val.clone());
        }
    }
    if let Some((_, Some(val))) = resolved.get(KEY_SUMMARY_PROMPT) {
        if is_valid_summary_prompt(val) {
            prefs.summary_prompt = Some(val.clone());
        }
    }
    prefs
}

fn is_valid_theme(v: &str) -> bool {
    matches!(v, "system" | "dark" | "light")
}

fn is_valid_archive_format(v: &str) -> bool {
    matches!(v, "ogg" | "flac" | "wav" | "mp3")
}

fn is_valid_capture_app(v: &str) -> bool {
    let trimmed = v.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 512 {
        return false;
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return false;
    }
    trimmed.to_ascii_lowercase().ends_with(".exe")
}

fn is_valid_summary_prompt(v: &str) -> bool {
    let trimmed = v.trim();
    !trimmed.is_empty() && trimmed.chars().count() <= 8000
}

fn match_allowlisted_key(raw_key: &[u8]) -> Option<&'static str> {
    let rest = raw_key.strip_prefix(ORIGIN_PREFIX)?;
    let decoded = decode_leveldb_string(rest)?;
    match decoded.as_str() {
        KEY_THEME => Some(KEY_THEME),
        KEY_ARCHIVE_FORMAT => Some(KEY_ARCHIVE_FORMAT),
        KEY_LAST_CAPTURE_APP => Some(KEY_LAST_CAPTURE_APP),
        KEY_SUMMARY_PROMPT => Some(KEY_SUMMARY_PROMPT),
        _ => None,
    }
}

/// Decodes Chromium LocalStorage DOMStorage strings:
/// - `0x01` + UTF-8 bytes
/// - `0x00` + UTF-16LE bytes
/// - Fallback: direct UTF-8 if no encoding tag byte (for key suffixes without tag)
fn decode_leveldb_string(bytes: &[u8]) -> Option<String> {
    let (&tag, payload) = bytes.split_first()?;
    match tag {
        0x01 => std::str::from_utf8(payload).ok().map(str::to_owned),
        0x00 => {
            if payload.len() % 2 != 0 {
                return None;
            }
            let units: Vec<u16> = payload
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16(&units).ok()
        }
        _ => std::str::from_utf8(bytes).ok().map(str::to_owned),
    }
}

/// Decodes strictly tagged LevelDB LocalStorage values (`0x01` UTF-8 or `0x00` UTF-16LE).
fn decode_leveldb_value(bytes: &[u8]) -> Option<String> {
    let (&tag, payload) = bytes.split_first()?;
    match tag {
        0x01 => std::str::from_utf8(payload).ok().map(str::to_owned),
        0x00 => {
            if payload.len() % 2 != 0 {
                return None;
            }
            let units: Vec<u16> = payload
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16(&units).ok()
        }
        _ => None,
    }
}

fn record_entry(
    resolved: &mut BTreeMap<&'static str, (u64, Option<String>)>,
    raw_key: &[u8],
    seq: u64,
    is_put: bool,
    raw_val: &[u8],
) {
    let Some(key_name) = match_allowlisted_key(raw_key) else {
        return;
    };
    let should_replace = match resolved.get(key_name) {
        Some((prev_seq, _)) => seq >= *prev_seq,
        None => true,
    };
    if !should_replace {
        return;
    }
    if is_put {
        if let Some(val) = decode_leveldb_value(raw_val) {
            resolved.insert(key_name, (seq, Some(val)));
        }
    } else {
        resolved.insert(key_name, (seq, None));
    }
}

// ---- LevelDB Write-Ahead Log (*.log) parser ----

const LOG_BLOCK_SIZE: usize = 32_768;
const LOG_HEADER_SIZE: usize = 7;

fn parse_log_bytes(
    bytes: &[u8],
    resolved: &mut BTreeMap<&'static str, (u64, Option<String>)>,
    fallback_seq: &mut u64,
) {
    let mut offset = 0usize;
    let mut fragmented = Vec::new();
    let mut in_fragment = false;

    while offset < bytes.len() {
        let block_rem = LOG_BLOCK_SIZE - (offset % LOG_BLOCK_SIZE);
        if block_rem < LOG_HEADER_SIZE {
            offset += block_rem;
            continue;
        }
        if offset + LOG_HEADER_SIZE > bytes.len() {
            break;
        }
        let header = &bytes[offset..offset + LOG_HEADER_SIZE];
        let length = u16::from_le_bytes([header[4], header[5]]) as usize;
        let rec_type = header[6];
        offset += LOG_HEADER_SIZE;

        if rec_type == 0 && length == 0 {
            // Zero-padded trailer at end of block.
            let next_block = ((offset - LOG_HEADER_SIZE) / LOG_BLOCK_SIZE + 1) * LOG_BLOCK_SIZE;
            offset = next_block;
            continue;
        }
        if length > block_rem - LOG_HEADER_SIZE || offset + length > bytes.len() {
            break;
        }
        let payload = &bytes[offset..offset + length];
        offset += length;

        match rec_type {
            1 => {
                // FULL
                fragmented.clear();
                in_fragment = false;
                parse_write_batch(payload, resolved, fallback_seq);
            }
            2 => {
                // FIRST
                fragmented.clear();
                fragmented.extend_from_slice(payload);
                in_fragment = true;
            }
            3 => {
                // MIDDLE
                if in_fragment {
                    fragmented.extend_from_slice(payload);
                }
            }
            4 => {
                // LAST
                if in_fragment {
                    fragmented.extend_from_slice(payload);
                    parse_write_batch(&fragmented, resolved, fallback_seq);
                    fragmented.clear();
                    in_fragment = false;
                }
            }
            _ => {
                fragmented.clear();
                in_fragment = false;
            }
        }
    }
}

fn parse_write_batch(
    batch: &[u8],
    resolved: &mut BTreeMap<&'static str, (u64, Option<String>)>,
    fallback_seq: &mut u64,
) {
    if batch.len() < 12 {
        return;
    }
    let base_seq = u64::from_le_bytes(batch[0..8].try_into().unwrap());
    let count = u32::from_le_bytes(batch[8..12].try_into().unwrap());
    let mut pos = 12usize;

    for i in 0..count {
        if pos >= batch.len() {
            break;
        }
        let tag = batch[pos];
        pos += 1;
        let Some(key) = read_length_prefixed(batch, &mut pos) else {
            break;
        };
        let seq = base_seq.saturating_add(u64::from(i)).max(*fallback_seq);
        *fallback_seq = seq.saturating_add(1);
        match tag {
            1 => {
                let Some(val) = read_length_prefixed(batch, &mut pos) else {
                    break;
                };
                record_entry(resolved, key, seq, true, val);
            }
            0 => {
                record_entry(resolved, key, seq, false, &[]);
            }
            _ => break,
        }
    }
}

fn read_length_prefixed<'a>(buf: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
    let len = read_varint32(buf, pos)? as usize;
    if *pos + len > buf.len() {
        return None;
    }
    let slice = &buf[*pos..*pos + len];
    *pos += len;
    Some(slice)
}

fn read_varint32(buf: &[u8], pos: &mut usize) -> Option<u32> {
    let mut result = 0u32;
    for shift in (0..35).step_by(7) {
        let byte = *buf.get(*pos)?;
        *pos += 1;
        result |= u32::from(byte & 0x7f) << shift;
        if (byte & 0x80) == 0 {
            return Some(result);
        }
    }
    None
}

fn read_varint64(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut result = 0u64;
    for shift in (0..70).step_by(7) {
        let byte = *buf.get(*pos)?;
        *pos += 1;
        result |= u64::from(byte & 0x7f) << shift;
        if (byte & 0x80) == 0 {
            return Some(result);
        }
    }
    None
}

// ---- LevelDB SSTable (*.ldb) parser ----

const SSTABLE_MAGIC: u64 = 0xdb47_7524_8b80_fb57;
const SSTABLE_FOOTER_SIZE: usize = 48;
const BLOCK_TRAILER_SIZE: usize = 5;

fn parse_ldb_bytes(
    bytes: &[u8],
    resolved: &mut BTreeMap<&'static str, (u64, Option<String>)>,
    fallback_seq: &mut u64,
) {
    if bytes.len() < SSTABLE_FOOTER_SIZE {
        return;
    }
    let footer = &bytes[bytes.len() - SSTABLE_FOOTER_SIZE..];
    let magic = u64::from_le_bytes(footer[40..48].try_into().unwrap());
    if magic != SSTABLE_MAGIC {
        return;
    }

    let mut pos = 0usize;
    // Skip metaindex handle
    let Some(_meta_offset) = read_varint64(footer, &mut pos) else {
        return;
    };
    let Some(_meta_size) = read_varint64(footer, &mut pos) else {
        return;
    };
    // Read index handle
    let Some(index_offset) = read_varint64(footer, &mut pos) else {
        return;
    };
    let Some(index_size) = read_varint64(footer, &mut pos) else {
        return;
    };

    let Some(index_block) = read_sstable_block(bytes, index_offset as usize, index_size as usize)
    else {
        return;
    };

    let mut data_handles = Vec::new();
    for (_key, handle_bytes) in iter_block_entries(&index_block) {
        let mut hpos = 0usize;
        if let (Some(off), Some(sz)) = (
            read_varint64(&handle_bytes, &mut hpos),
            read_varint64(&handle_bytes, &mut hpos),
        ) {
            data_handles.push((off as usize, sz as usize));
        }
    }

    for (off, sz) in data_handles {
        let Some(block) = read_sstable_block(bytes, off, sz) else {
            continue;
        };
        for (internal_key, val) in iter_block_entries(&block) {
            // LevelDB internal key = user_key + 8-byte trailer ((seq << 8) | type)
            if internal_key.len() < 8 {
                continue;
            }
            let split = internal_key.len() - 8;
            let user_key = &internal_key[..split];
            let trailer = u64::from_le_bytes(internal_key[split..].try_into().unwrap());
            let val_type = (trailer & 0xff) as u8;
            let seq = (trailer >> 8).max(*fallback_seq);
            *fallback_seq = seq.saturating_add(1);
            match val_type {
                1 => record_entry(resolved, user_key, seq, true, &val),
                0 => record_entry(resolved, user_key, seq, false, &[]),
                _ => {}
            }
        }
    }
}

fn read_sstable_block(file: &[u8], offset: usize, size: usize) -> Option<Vec<u8>> {
    let end = offset.checked_add(size)?.checked_add(BLOCK_TRAILER_SIZE)?;
    if end > file.len() {
        return None;
    }
    let raw = &file[offset..offset + size];
    let compression_type = file[offset + size];
    match compression_type {
        0 => Some(raw.to_vec()),
        1 => snappy_decompress(raw),
        _ => None,
    }
}

fn iter_block_entries(block: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
    if block.len() < 4 {
        return Vec::new();
    }
    let num_restarts = u32::from_le_bytes(block[block.len() - 4..].try_into().unwrap()) as usize;
    let restarts_bytes = num_restarts.saturating_mul(4).saturating_add(4);
    if restarts_bytes > block.len() {
        return Vec::new();
    }
    let data_end = block.len() - restarts_bytes;
    let mut pos = 0usize;
    let mut prev_key: Vec<u8> = Vec::new();
    let mut out = Vec::new();

    while pos < data_end {
        let Some(shared) = read_varint32(block, &mut pos).map(|v| v as usize) else {
            break;
        };
        let Some(unshared) = read_varint32(block, &mut pos).map(|v| v as usize) else {
            break;
        };
        let Some(val_len) = read_varint32(block, &mut pos).map(|v| v as usize) else {
            break;
        };
        if shared > prev_key.len() || pos + unshared + val_len > data_end {
            break;
        }
        let mut key = Vec::with_capacity(shared + unshared);
        key.extend_from_slice(&prev_key[..shared]);
        key.extend_from_slice(&block[pos..pos + unshared]);
        pos += unshared;
        let val = block[pos..pos + val_len].to_vec();
        pos += val_len;
        prev_key = key.clone();
        out.push((key, val));
    }

    out
}

fn snappy_decompress(input: &[u8]) -> Option<Vec<u8>> {
    let mut pos = 0usize;
    let uncompressed_len = read_varint32(input, &mut pos)? as usize;
    if uncompressed_len > 16 * 1024 * 1024 {
        return None;
    }
    let mut out = Vec::with_capacity(uncompressed_len);

    while pos < input.len() && out.len() < uncompressed_len {
        let tag = input[pos];
        pos += 1;
        match tag & 0x03 {
            0 => {
                let len_m1 = (tag >> 2) as usize;
                let lit_len = if len_m1 < 60 {
                    len_m1 + 1
                } else {
                    let extra_bytes = len_m1 - 59;
                    if pos + extra_bytes > input.len() {
                        return None;
                    }
                    let mut n = 0usize;
                    for i in 0..extra_bytes {
                        n |= (input[pos + i] as usize) << (8 * i);
                    }
                    pos += extra_bytes;
                    n + 1
                };
                if pos + lit_len > input.len() {
                    return None;
                }
                out.extend_from_slice(&input[pos..pos + lit_len]);
                pos += lit_len;
            }
            1 => {
                let len = (((tag >> 2) & 0x07) as usize) + 4;
                let high = ((tag >> 5) as usize) << 8;
                let low = *input.get(pos)? as usize;
                pos += 1;
                let offset = high | low;
                if offset == 0 || offset > out.len() {
                    return None;
                }
                for _ in 0..len {
                    let b = out[out.len() - offset];
                    out.push(b);
                }
            }
            2 => {
                let len = ((tag >> 2) as usize) + 1;
                if pos + 2 > input.len() {
                    return None;
                }
                let offset = u16::from_le_bytes([input[pos], input[pos + 1]]) as usize;
                pos += 2;
                if offset == 0 || offset > out.len() {
                    return None;
                }
                for _ in 0..len {
                    let b = out[out.len() - offset];
                    out.push(b);
                }
            }
            _ => {
                let len = ((tag >> 2) as usize) + 1;
                if pos + 4 > input.len() {
                    return None;
                }
                let offset = u32::from_le_bytes(input[pos..pos + 4].try_into().unwrap()) as usize;
                pos += 4;
                if offset == 0 || offset > out.len() {
                    return None;
                }
                for _ in 0..len {
                    let b = out[out.len() - offset];
                    out.push(b);
                }
            }
        }
    }

    if out.len() == uncompressed_len {
        Some(out)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn write_varint32(out: &mut Vec<u8>, mut v: u32) {
        while v >= 0x80 {
            out.push(((v & 0x7f) as u8) | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }

    fn write_varint64(out: &mut Vec<u8>, mut v: u64) {
        while v >= 0x80 {
            out.push(((v & 0x7f) as u8) | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }

    fn utf16le_bytes(s: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity(s.len() * 2);
        for u in s.encode_utf16() {
            out.extend_from_slice(&u.to_le_bytes());
        }
        out
    }

    fn make_dom_key(key: &str, utf16: bool) -> Vec<u8> {
        let mut out = ORIGIN_PREFIX.to_vec();
        if utf16 {
            out.push(0x00);
            out.extend_from_slice(&utf16le_bytes(key));
        } else {
            out.push(0x01);
            out.extend_from_slice(key.as_bytes());
        }
        out
    }

    fn make_dom_val(val: &str, utf16: bool) -> Vec<u8> {
        let mut out = Vec::new();
        if utf16 {
            out.push(0x00);
            out.extend_from_slice(&utf16le_bytes(val));
        } else {
            out.push(0x01);
            out.extend_from_slice(val.as_bytes());
        }
        out
    }

    fn build_log_record(seq: u64, entries: &[(u8, Vec<u8>, Vec<u8>)]) -> Vec<u8> {
        let mut batch = Vec::new();
        batch.extend_from_slice(&seq.to_le_bytes());
        batch.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for (tag, k, v) in entries {
            batch.push(*tag);
            write_varint32(&mut batch, k.len() as u32);
            batch.extend_from_slice(k);
            if *tag == 1 {
                write_varint32(&mut batch, v.len() as u32);
                batch.extend_from_slice(v);
            }
        }
        let mut rec = Vec::new();
        rec.extend_from_slice(&0u32.to_le_bytes()); // crc ignored by read-only scanner
        rec.extend_from_slice(&(batch.len() as u16).to_le_bytes());
        rec.push(1); // FULL record
        rec.extend_from_slice(&batch);
        rec
    }

    fn build_sstable(entries: Vec<(Vec<u8>, u64, u8, Vec<u8>)>, snappy: bool) -> Vec<u8> {
        let mut data_block = Vec::new();
        for (user_key, seq, kind, val) in entries {
            let mut ikey = user_key;
            let trailer = (seq << 8) | u64::from(kind);
            ikey.extend_from_slice(&trailer.to_le_bytes());
            write_varint32(&mut data_block, 0);
            write_varint32(&mut data_block, ikey.len() as u32);
            write_varint32(&mut data_block, val.len() as u32);
            data_block.extend_from_slice(&ikey);
            data_block.extend_from_slice(&val);
        }
        data_block.extend_from_slice(&0u32.to_le_bytes()); // restart[0] = 0
        data_block.extend_from_slice(&1u32.to_le_bytes()); // num_restarts = 1

        let payload = if snappy {
            // Simple literal-only Snappy frame for test fixture
            let mut s = Vec::new();
            write_varint32(&mut s, data_block.len() as u32);
            let mut idx = 0usize;
            while idx < data_block.len() {
                let chunk_len = (data_block.len() - idx).min(60);
                s.push(((chunk_len - 1) as u8) << 2);
                s.extend_from_slice(&data_block[idx..idx + chunk_len]);
                idx += chunk_len;
            }
            s
        } else {
            data_block
        };

        let mut file = Vec::new();
        let data_offset = 0u64;
        let data_size = payload.len() as u64;
        file.extend_from_slice(&payload);
        file.push(if snappy { 1 } else { 0 });
        file.extend_from_slice(&0u32.to_le_bytes());

        // Index block pointing to data block
        let mut data_handle = Vec::new();
        write_varint64(&mut data_handle, data_offset);
        write_varint64(&mut data_handle, data_size);

        let index_offset = file.len() as u64;
        let mut index_block = Vec::new();
        let sep_key = b"z";
        write_varint32(&mut index_block, 0);
        write_varint32(&mut index_block, sep_key.len() as u32);
        write_varint32(&mut index_block, data_handle.len() as u32);
        index_block.extend_from_slice(sep_key);
        index_block.extend_from_slice(&data_handle);
        index_block.extend_from_slice(&0u32.to_le_bytes());
        index_block.extend_from_slice(&1u32.to_le_bytes());
        let index_size = index_block.len() as u64;
        file.extend_from_slice(&index_block);
        file.push(0); // uncompressed
        file.extend_from_slice(&0u32.to_le_bytes());

        let mut footer = Vec::new();
        write_varint64(&mut footer, 0);
        write_varint64(&mut footer, 0);
        write_varint64(&mut footer, index_offset);
        write_varint64(&mut footer, index_size);
        footer.resize(40, 0);
        footer.extend_from_slice(&SSTABLE_MAGIC.to_le_bytes());
        file.extend_from_slice(&footer);
        file
    }

    fn temp_leveldb_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("voxsten-wv-{tag}-{}-{nanos}", std::process::id()));
        let ldb = root.join("EBWebView/Default/Local Storage/leveldb");
        fs::create_dir_all(&ldb).unwrap();
        root
    }

    #[test]
    fn parses_utf8_and_utf16le_from_log_and_snappy_ldb() {
        let root = temp_leveldb_dir("mix");
        let ldb_dir = root.join("EBWebView/Default/Local Storage/leveldb");

        // .ldb with UTF-8 theme (seq 10) + ignored key + oversized invalid prompt
        let ldb_bytes = build_sstable(
            vec![
                (make_dom_key(KEY_THEME, false), 10, 1, make_dom_val("light", false)),
                (make_dom_key("gigaam.secret-ignored", false), 11, 1, make_dom_val("nope", false)),
                (make_dom_key(KEY_ARCHIVE_FORMAT, true), 12, 1, make_dom_val("flac", true)),
                // Different origin must be ignored
                (b"_https://evil.example\x00\x01theme".to_vec(), 99, 1, make_dom_val("dark", false)),
            ],
            true,
        );
        fs::write(ldb_dir.join("000003.ldb"), ldb_bytes).unwrap();

        // .log overrides theme to dark (seq 20) and sets UTF-16LE Cyrillic prompt + exe path
        let log_bytes = build_log_record(
            20,
            &[
                (1, make_dom_key(KEY_THEME, false), make_dom_val("dark", false)),
                (
                    1,
                    make_dom_key(KEY_LAST_CAPTURE_APP, true),
                    make_dom_val(r"C:\Program Files\AyuGram\AyuGram.exe", true),
                ),
                (
                    1,
                    make_dom_key(KEY_SUMMARY_PROMPT, false),
                    make_dom_val("Сделай краткое саммари", true),
                ),
            ],
        );
        fs::write(ldb_dir.join("000004.log"), log_bytes).unwrap();

        let prefs = read_webview_prefs(&root);
        assert_eq!(prefs.theme.as_deref(), Some("dark"));
        assert_eq!(prefs.archive_format.as_deref(), Some("flac"));
        assert_eq!(
            prefs.last_capture_app.as_deref(),
            Some(r"C:\Program Files\AyuGram\AyuGram.exe")
        );
        assert_eq!(prefs.summary_prompt.as_deref(), Some("Сделай краткое саммари"));

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_invalid_allowlist_values_and_honors_deletions() {
        let root = temp_leveldb_dir("invalid");
        let ldb_dir = root.join("EBWebView/Default/Local Storage/leveldb");

        let mut log_bytes = build_log_record(
            1,
            &[
                (1, make_dom_key(KEY_THEME, false), make_dom_val("neon-pink", false)),
                (1, make_dom_key(KEY_ARCHIVE_FORMAT, false), make_dom_val("opus", false)),
                (1, make_dom_key(KEY_LAST_CAPTURE_APP, false), make_dom_val("not_an_app.bat", false)),
                (1, make_dom_key(KEY_SUMMARY_PROMPT, false), make_dom_val(&"a".repeat(8001), false)),
            ],
        );
        // Add a valid theme then delete it at a higher sequence
        log_bytes.extend_from_slice(&build_log_record(
            10,
            &[(1, make_dom_key(KEY_ARCHIVE_FORMAT, false), make_dom_val("ogg", false))],
        ));
        log_bytes.extend_from_slice(&build_log_record(
            11,
            &[(0, make_dom_key(KEY_ARCHIVE_FORMAT, false), Vec::new())],
        ));
        fs::write(ldb_dir.join("000001.log"), log_bytes).unwrap();

        let prefs = read_webview_prefs(&root);
        assert!(prefs.is_empty());

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn missing_webview_directory_returns_empty_without_error() {
        let prefs = read_webview_prefs(Path::new("C:/nonexistent-voxsten-webview-test"));
        assert!(prefs.is_empty());
    }
}
