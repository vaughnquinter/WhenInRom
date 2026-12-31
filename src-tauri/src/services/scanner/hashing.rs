use crate::services::scanner::ScannedCandidate;
use crc32fast::Hasher as Crc32Hasher;
use md5::{Digest as Md5Digest, Md5};
use sha1::Sha1;
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

#[derive(Copy, Clone, PartialEq, Eq)]
enum N64SwapMode {
    None,
    Swap16,
    Swap32,
}

impl N64SwapMode {
    fn detect(head: &[u8]) -> Self {
        if head.len() < 4 {
            return Self::None;
        }
        match &head[0..4] {
            [0x37, 0x80, 0x40, 0x12] => Self::Swap16,
            [0x40, 0x12, 0x37, 0x80] => Self::Swap32,
            _ => Self::None,
        }
    }
}

struct SwappedHasher {
    mode: N64SwapMode,
    carry: [u8; 4],
    carry_len: usize,
    crc: Crc32Hasher,
    md5: Md5,
    sha1: Sha1,
}

impl SwappedHasher {
    fn new(mode: N64SwapMode) -> Self {
        Self {
            mode,
            carry: [0u8; 4],
            carry_len: 0,
            crc: Crc32Hasher::new(),
            md5: Md5::new(),
            sha1: Sha1::new(),
        }
    }

    fn emit_chunk(&mut self, bytes: &[u8]) {
        self.crc.update(bytes);
        self.md5.update(bytes);
        self.sha1.update(bytes);
    }

    fn update(&mut self, input: &[u8]) {
        let word_size = match self.mode {
            N64SwapMode::None => return,
            N64SwapMode::Swap16 => 2,
            N64SwapMode::Swap32 => 4,
        };

        let mut offset = 0;
        if self.carry_len > 0 {
            while self.carry_len < word_size && offset < input.len() {
                self.carry[self.carry_len] = input[offset];
                self.carry_len += 1;
                offset += 1;
            }
            if self.carry_len == word_size {
                let mut swapped = [0u8; 4];
                if word_size == 2 {
                    swapped[0] = self.carry[1];
                    swapped[1] = self.carry[0];
                    self.emit_chunk(&swapped[0..2]);
                } else {
                    swapped[0] = self.carry[3];
                    swapped[1] = self.carry[2];
                    swapped[2] = self.carry[1];
                    swapped[3] = self.carry[0];
                    self.emit_chunk(&swapped[0..4]);
                }
                self.carry_len = 0;
            }
        }

        let rem = &input[offset..];
        let full_len = (rem.len() / word_size) * word_size;
        if full_len > 0 {
            let mut out = vec![0u8; full_len];
            if word_size == 2 {
                for (dst, src) in out
                    .as_chunks_mut::<2>()
                    .0
                    .iter_mut()
                    .zip(rem[..full_len].as_chunks::<2>().0.iter())
                {
                    dst[0] = src[1];
                    dst[1] = src[0];
                }
            } else {
                for (dst, src) in out
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(rem[..full_len].as_chunks::<4>().0.iter())
                {
                    dst[0] = src[3];
                    dst[1] = src[2];
                    dst[2] = src[1];
                    dst[3] = src[0];
                }
            }
            self.emit_chunk(&out);
        }

        let tail = &rem[full_len..];
        if !tail.is_empty() {
            self.carry[..tail.len()].copy_from_slice(tail);
            self.carry_len = tail.len();
        }
    }

    fn finalize(mut self) -> (String, String, String) {
        if self.carry_len > 0 {
            let len = self.carry_len;
            let tail = self.carry;
            self.emit_chunk(&tail[..len]);
        }
        (
            format!("{:08x}", self.crc.finalize()),
            hex::encode(self.md5.finalize()),
            hex::encode(self.sha1.finalize()),
        )
    }
}

pub fn inspect_loose_file(
    path: &Path,
    ext: &str,
    dat_sizes: &HashSet<i64>,
    sizes_needing_sha_md5: &HashSet<i64>,
    any_sizeless_no_crc: bool,
) -> Option<ScannedCandidate> {
    let file = File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    let file_size = meta.len() as i64;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();

    if file_size > 33_554_432 && !dat_sizes.is_empty() && !dat_sizes.contains(&file_size) {
        return Some(ScannedCandidate {
            file_path: path.display().to_string(),
            file_name,
            archive_member: None,
            size: file_size,
            crc: None,
            md5: None,
            sha1: None,
            headerless_size: None,
            headerless_crc: None,
            headerless_md5: None,
            headerless_sha1: None,
            disc_game_id: None,
            disc_num: None,
            disc_rev: None,
            disc_title: None,
            verified_format: Some("loose".to_string()),
        });
    }

    let compute_md5_sha1 = file_size <= 16_777_216
        || any_sizeless_no_crc
        || sizes_needing_sha_md5.contains(&file_size);

    let mut reader = BufReader::with_capacity(256 * 1024, file);
    let mut header_buf = [0u8; 512];
    let head_read = read_up_to(&mut reader, &mut header_buf);

    let header_skip = detect_rom_header_skip(ext, file_size, &header_buf[..head_read]);
    let swap_mode = if header_skip == 0 {
        N64SwapMode::detect(&header_buf[..head_read])
    } else {
        N64SwapMode::None
    };

    let mut crc_full = Crc32Hasher::new();
    let mut md5_full = compute_md5_sha1.then(Md5::new);
    let mut sha1_full = compute_md5_sha1.then(Sha1::new);

    crc_full.update(&header_buf[..head_read]);
    if let Some(ref mut m) = md5_full {
        m.update(&header_buf[..head_read]);
    }
    if let Some(ref mut s) = sha1_full {
        s.update(&header_buf[..head_read]);
    }

    let mut crc_hl = Crc32Hasher::new();
    let mut md5_hl = compute_md5_sha1.then(Md5::new);
    let mut sha1_hl = compute_md5_sha1.then(Sha1::new);
    let mut swapped_hasher =
        (swap_mode != N64SwapMode::None).then(|| SwappedHasher::new(swap_mode));

    if header_skip > 0 && head_read > header_skip {
        let slice = &header_buf[header_skip..head_read];
        crc_hl.update(slice);
        if let Some(ref mut m) = md5_hl {
            m.update(slice);
        }
        if let Some(ref mut s) = sha1_hl {
            s.update(slice);
        }
    }
    if let Some(ref mut sh) = swapped_hasher {
        sh.update(&header_buf[..head_read]);
    }

    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => return None,
        };
        let chunk = &buf[..n];
        crc_full.update(chunk);
        if let Some(ref mut m) = md5_full {
            m.update(chunk);
        }
        if let Some(ref mut s) = sha1_full {
            s.update(chunk);
        }

        if header_skip > 0 {
            crc_hl.update(chunk);
            if let Some(ref mut m) = md5_hl {
                m.update(chunk);
            }
            if let Some(ref mut s) = sha1_hl {
                s.update(chunk);
            }
        }
        if let Some(ref mut sh) = swapped_hasher {
            sh.update(chunk);
        }
    }

    let crc = format!("{:08x}", crc_full.finalize());
    let md5 = md5_full.map(|m| hex::encode(m.finalize()));
    let sha1 = sha1_full.map(|s| hex::encode(s.finalize()));

    let (hl_size, hl_crc, hl_md5, hl_sha1) = if header_skip > 0 && file_size > header_skip as i64 {
        (
            Some(file_size - header_skip as i64),
            Some(format!("{:08x}", crc_hl.finalize())),
            md5_hl.map(|m| hex::encode(m.finalize())),
            sha1_hl.map(|s| hex::encode(s.finalize())),
        )
    } else if let Some(sh) = swapped_hasher {
        let (scrc, smd5, ssha1) = sh.finalize();
        (Some(file_size), Some(scrc), Some(smd5), Some(ssha1))
    } else {
        (None, None, None, None)
    };

    Some(ScannedCandidate {
        file_path: path.display().to_string(),
        file_name,
        archive_member: None,
        size: file_size,
        crc: Some(crc),
        md5,
        sha1,
        headerless_size: hl_size,
        headerless_crc: hl_crc,
        headerless_md5: hl_md5,
        headerless_sha1: hl_sha1,
        disc_game_id: None,
        disc_num: None,
        disc_rev: None,
        disc_title: None,
        verified_format: Some("loose".to_string()),
    })
}

pub struct FullHashResult {
    pub size: i64,
    pub crc: String,
    pub md5: String,
    pub sha1: String,
    pub headerless_size: Option<i64>,
    pub headerless_crc: Option<String>,
    pub headerless_md5: Option<String>,
    pub headerless_sha1: Option<String>,
}

pub fn hash_reader_full<R: Read + ?Sized>(
    reader: &mut R,
    ext: &str,
    known_size: Option<i64>,
) -> std::io::Result<FullHashResult> {
    let mut header_buf = [0u8; 512];
    let head_read = read_up_to(reader, &mut header_buf);

    let effective_size = known_size.unwrap_or(head_read as i64);
    let header_skip = detect_rom_header_skip(ext, effective_size, &header_buf[..head_read]);
    let swap_mode = if header_skip == 0 {
        N64SwapMode::detect(&header_buf[..head_read])
    } else {
        N64SwapMode::None
    };

    let mut total_bytes: i64 = head_read as i64;
    let mut crc_full = Crc32Hasher::new();
    let mut md5_full = Md5::new();
    let mut sha1_full = Sha1::new();

    crc_full.update(&header_buf[..head_read]);
    md5_full.update(&header_buf[..head_read]);
    sha1_full.update(&header_buf[..head_read]);

    let mut crc_hl = Crc32Hasher::new();
    let mut md5_hl = Md5::new();
    let mut sha1_hl = Sha1::new();
    let mut swapped_hasher =
        (swap_mode != N64SwapMode::None).then(|| SwappedHasher::new(swap_mode));

    if header_skip > 0 && head_read > header_skip {
        let slice = &header_buf[header_skip..head_read];
        crc_hl.update(slice);
        md5_hl.update(slice);
        sha1_hl.update(slice);
    }
    if let Some(ref mut sh) = swapped_hasher {
        sh.update(&header_buf[..head_read]);
    }

    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total_bytes += n as i64;
        let chunk = &buf[..n];
        crc_full.update(chunk);
        md5_full.update(chunk);
        sha1_full.update(chunk);

        if header_skip > 0 {
            crc_hl.update(chunk);
            md5_hl.update(chunk);
            sha1_hl.update(chunk);
        }
        if let Some(ref mut sh) = swapped_hasher {
            sh.update(chunk);
        }
    }

    let (hl_size, hl_crc, hl_md5, hl_sha1) = if header_skip > 0 && total_bytes > header_skip as i64
    {
        (
            Some(total_bytes - header_skip as i64),
            Some(format!("{:08x}", crc_hl.finalize())),
            Some(hex::encode(md5_hl.finalize())),
            Some(hex::encode(sha1_hl.finalize())),
        )
    } else if let Some(sh) = swapped_hasher {
        let (scrc, smd5, ssha1) = sh.finalize();
        (Some(total_bytes), Some(scrc), Some(smd5), Some(ssha1))
    } else {
        (None, None, None, None)
    };

    Ok(FullHashResult {
        size: total_bytes,
        crc: format!("{:08x}", crc_full.finalize()),
        md5: hex::encode(md5_full.finalize()),
        sha1: hex::encode(sha1_full.finalize()),
        headerless_size: hl_size,
        headerless_crc: hl_crc,
        headerless_md5: hl_md5,
        headerless_sha1: hl_sha1,
    })
}

pub fn hash_loose_file_full(path: &Path) -> std::io::Result<FullHashResult> {
    let file = File::open(path)?;
    let size = file.metadata()?.len() as i64;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut reader = BufReader::with_capacity(256 * 1024, file);
    hash_reader_full(&mut reader, &ext, Some(size))
}

pub fn read_up_to<R: Read + ?Sized>(reader: &mut R, buf: &mut [u8]) -> usize {
    let mut total = 0;
    while total < buf.len() {
        match reader.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(_) => break,
        }
    }
    total
}

pub fn detect_rom_header_skip(ext: &str, file_size: i64, head: &[u8]) -> usize {
    if ext == "nes" && head.len() >= 4 && &head[0..4] == b"NES\x1a" {
        return 16;
    }
    if ext == "fds" && head.len() >= 4 && &head[0..4] == b"FDS\x1a" {
        return 16;
    }
    if ext == "lnx" && head.len() >= 4 && &head[0..4] == b"LYNX" {
        return 64;
    }
    if ext == "a78" && head.len() >= 10 && &head[1..10] == b"ATARI7800" {
        return 128;
    }
    if (ext == "smc" || ext == "sfc" || ext == "swc" || ext == "fig") && file_size % 1024 == 512 {
        return 512;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_rom_headers() {
        assert_eq!(
            detect_rom_header_skip("nes", 40976, b"NES\x1a\x02\x01\x00\x00"),
            16
        );
        assert_eq!(detect_rom_header_skip("fds", 65516, b"FDS\x1a\x01"), 16);
        assert_eq!(detect_rom_header_skip("lnx", 131136, b"LYNX\x00\x01"), 64);
        assert_eq!(
            detect_rom_header_skip("a78", 32896, b"\x01ATARI7800  "),
            128
        );
        assert_eq!(
            detect_rom_header_skip("sfc", 1048576 + 512, b"\x00\x00\x00\x00"),
            512
        );
        assert_eq!(
            detect_rom_header_skip("sfc", 1048576, b"\x00\x00\x00\x00"),
            0
        );
    }
}
