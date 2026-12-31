use crate::services::scanner::ScannedCandidate;
use crc32fast::Hasher as Crc32Hasher;
use flate2::read::DeflateDecoder;
use md5::{Digest as Md5Digest, Md5};
use sha1::Sha1;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Streams decompression of a PSP CSO (zlib deflate) or ZSO (LZ4 raw block) image
/// directly into CRC32/MD5/SHA1 hashers without writing multi-GB temporary files.
pub fn inspect_psp_cso_or_zso(path: &Path) -> Option<ScannedCandidate> {
    let mut file = File::open(path).ok()?;
    let file_size = file.metadata().ok()?.len() as i64;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();

    let mut header = [0u8; 24];
    file.read_exact(&mut header).ok()?;
    let is_cso = &header[0..4] == b"CISO";
    let is_zso = &header[0..4] == b"ZISO";
    if !is_cso && !is_zso {
        return None;
    }

    let header_size = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
    // GameCube/Wii CISO uses header[8] == 1 and header_size == 0x8000 (not PSP 0x18 header)
    if is_cso && header_size != 0x18 {
        return None;
    }

    let total_bytes = u64::from_le_bytes([
        header[8], header[9], header[10], header[11], header[12], header[13], header[14],
        header[15],
    ]);
    let block_size = u32::from_le_bytes([header[16], header[17], header[18], header[19]]) as usize;
    let index_shift = header[21];

    if block_size == 0 || total_bytes == 0 || block_size > 16 * 1024 * 1024 {
        return None;
    }

    let num_blocks = total_bytes.div_ceil(block_size as u64) as usize;
    if num_blocks == 0 || num_blocks > 4_000_000 {
        return None;
    }

    // Read block index table (num_blocks + 1 u32 entries)
    let mut index_bytes = vec![0u8; (num_blocks + 1) * 4];
    file.seek(SeekFrom::Start(24)).ok()?;
    file.read_exact(&mut index_bytes).ok()?;

    let indices: Vec<u32> = index_bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();

    let mut crc = Crc32Hasher::new();
    let mut md5 = Md5::new();
    let mut sha1 = Sha1::new();
    let mut remaining = total_bytes;
    let mut comp_buf = Vec::new();
    let mut raw_buf = vec![0u8; block_size];

    for i in 0..num_blocks {
        let idx_val = indices[i];
        let next_val = indices[i + 1];
        let is_uncompressed = (idx_val & 0x8000_0000) != 0;
        let offset = ((idx_val & 0x7FFF_FFFF) as u64) << index_shift;
        let next_offset = ((next_val & 0x7FFF_FFFF) as u64) << index_shift;
        let stored_len = next_offset.saturating_sub(offset) as usize;
        let expected_len = remaining.min(block_size as u64) as usize;

        if stored_len == 0 || stored_len > block_size * 2 + 4096 {
            return None;
        }
        file.seek(SeekFrom::Start(offset)).ok()?;
        comp_buf.resize(stored_len, 0);
        file.read_exact(&mut comp_buf).ok()?;

        let decoded: &[u8] = if is_uncompressed {
            let take = stored_len.min(expected_len);
            &comp_buf[..take]
        } else if is_cso {
            let mut decoder = DeflateDecoder::new(&comp_buf[..]);
            let mut n_total = 0usize;
            while n_total < expected_len {
                match decoder.read(&mut raw_buf[n_total..expected_len]) {
                    Ok(0) => break,
                    Ok(n) => n_total += n,
                    Err(_) => return None,
                }
            }
            &raw_buf[..n_total]
        } else {
            let n = lz4_flex::block::decompress_into(&comp_buf, &mut raw_buf[..expected_len])
                .ok()?;
            &raw_buf[..n]
        };

        crc.update(decoded);
        md5.update(decoded);
        sha1.update(decoded);
        remaining = remaining.saturating_sub(decoded.len() as u64);
    }

    Some(ScannedCandidate {
        file_path: path.display().to_string(),
        file_name,
        archive_member: None,
        size: file_size,
        crc: None,
        md5: None,
        sha1: None,
        headerless_size: Some(total_bytes as i64),
        headerless_crc: Some(format!("{:08x}", crc.finalize())),
        headerless_md5: Some(hex::encode(md5.finalize())),
        headerless_sha1: Some(hex::encode(sha1.finalize())),
        disc_game_id: None,
        disc_num: None,
        disc_rev: None,
        disc_title: None,
        verified_format: Some("cso".to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::DeflateEncoder;
    use flate2::Compression;
    use std::io::Write;

    fn build_synthetic_cso(payload: &[u8], block_size: usize) -> Vec<u8> {
        let num_blocks = payload.len().div_ceil(block_size);
        let data_start = 24 + (num_blocks + 1) * 4;
        let mut out = vec![0u8; data_start];
        out[0..4].copy_from_slice(b"CISO");
        out[4..8].copy_from_slice(&0x18u32.to_le_bytes());
        out[8..16].copy_from_slice(&(payload.len() as u64).to_le_bytes());
        out[16..20].copy_from_slice(&(block_size as u32).to_le_bytes());
        out[20] = 1; // version
        out[21] = 0; // align shift

        let mut offsets = Vec::with_capacity(num_blocks + 1);
        for chunk in payload.chunks(block_size) {
            offsets.push(out.len() as u32);
            let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
            enc.write_all(chunk).unwrap();
            let comp = enc.finish().unwrap();
            out.extend_from_slice(&comp);
        }
        offsets.push(out.len() as u32);

        for (i, off) in offsets.iter().enumerate() {
            let pos = 24 + i * 4;
            out[pos..pos + 4].copy_from_slice(&off.to_le_bytes());
        }
        out
    }

    fn build_synthetic_zso(payload: &[u8], block_size: usize) -> Vec<u8> {
        let num_blocks = payload.len().div_ceil(block_size);
        let data_start = 24 + (num_blocks + 1) * 4;
        let mut out = vec![0u8; data_start];
        out[0..4].copy_from_slice(b"ZISO");
        out[4..8].copy_from_slice(&0x18u32.to_le_bytes());
        out[8..16].copy_from_slice(&(payload.len() as u64).to_le_bytes());
        out[16..20].copy_from_slice(&(block_size as u32).to_le_bytes());
        out[20] = 1;
        out[21] = 0;

        let mut offsets = Vec::with_capacity(num_blocks + 1);
        for chunk in payload.chunks(block_size) {
            offsets.push(out.len() as u32);
            let comp = lz4_flex::block::compress(chunk);
            out.extend_from_slice(&comp);
        }
        offsets.push(out.len() as u32);

        for (i, off) in offsets.iter().enumerate() {
            let pos = 24 + i * 4;
            out[pos..pos + 4].copy_from_slice(&off.to_le_bytes());
        }
        out
    }

    #[test]
    fn streams_cso_and_zso_to_exact_iso_hashes() {
        let tmp = tempfile::tempdir().unwrap();
        let iso_payload = vec![0x42u8; 4096];
        let expected_crc = format!("{:08x}", crc32fast::hash(&iso_payload));

        let cso_path = tmp.path().join("game.cso");
        std::fs::write(&cso_path, build_synthetic_cso(&iso_payload, 2048)).unwrap();
        let cso_cand = inspect_psp_cso_or_zso(&cso_path).unwrap();
        assert_eq!(cso_cand.headerless_crc.as_deref(), Some(expected_crc.as_str()));
        assert_eq!(cso_cand.headerless_size, Some(4096));
        assert_eq!(cso_cand.verified_format.as_deref(), Some("cso"));

        let zso_path = tmp.path().join("game.zso");
        std::fs::write(&zso_path, build_synthetic_zso(&iso_payload, 2048)).unwrap();
        let zso_cand = inspect_psp_cso_or_zso(&zso_path).unwrap();
        assert_eq!(zso_cand.headerless_crc.as_deref(), Some(expected_crc.as_str()));
        assert_eq!(zso_cand.headerless_size, Some(4096));
    }
}
