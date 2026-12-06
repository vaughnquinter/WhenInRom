use std::fs;
use std::path::Path;

pub fn parse_cue_referenced_files(cue_path: &Path) -> Vec<String> {
    let Ok(content) = fs::read_to_string(cue_path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in content.lines() {
        let t = line.trim();
        if t.len() >= 5 && t[..5].eq_ignore_ascii_case("FILE ") {
            let rest = t[5..].trim();
            let file_ref = if let Some(stripped) = rest.strip_prefix('"') {
                stripped.split('"').next().unwrap_or("")
            } else {
                rest.split_whitespace().next().unwrap_or("")
            };
            if let Some(fname) = Path::new(file_ref).file_name().and_then(|s| s.to_str()) {
                out.push(fname.to_lowercase());
            }
        }
    }
    out
}

pub fn parse_gdi_referenced_files(gdi_path: &Path) -> Vec<String> {
    let Ok(content) = fs::read_to_string(gdi_path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in content.lines().skip(1) {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let file_ref = if let Some(first_q) = t.find('"') {
            t[first_q + 1..].split('"').next().unwrap_or("")
        } else {
            let parts: Vec<&str> = t.split_whitespace().collect();
            parts.get(4).copied().unwrap_or("")
        };
        if let Some(fname) = Path::new(file_ref).file_name().and_then(|s| s.to_str()) {
            out.push(fname.to_lowercase());
        }
    }
    out
}

pub fn parse_m3u_referenced_files(m3u_path: &Path) -> Vec<String> {
    let Ok(content) = fs::read_to_string(m3u_path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in content.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some(fname) = Path::new(t).file_name().and_then(|s| s.to_str()) {
            out.push(fname.to_lowercase());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cue_gdi_and_m3u_sidecars() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();

        let cue = dir.join("game.cue");
        fs::write(
            &cue,
            "FILE \"Game (USA) (Track 1).bin\" BINARY\n  TRACK 01 MODE2/2352\nFILE \"Game (USA) (Track 2).bin\" BINARY\n",
        )
        .unwrap();
        assert_eq!(
            parse_cue_referenced_files(&cue),
            vec![
                "game (usa) (track 1).bin".to_string(),
                "game (usa) (track 2).bin".to_string(),
            ]
        );

        let gdi = dir.join("disc.gdi");
        fs::write(
            &gdi,
            "3\n1 0 4 2352 track01.bin 0\n2 450 0 2352 \"track02.raw\" 0\n",
        )
        .unwrap();
        assert_eq!(
            parse_gdi_referenced_files(&gdi),
            vec!["track01.bin".to_string(), "track02.raw".to_string()]
        );

        let m3u = dir.join("multi.m3u");
        fs::write(&m3u, "# comment\nGame (Disc 1).cue\nGame (Disc 2).cue\n").unwrap();
        assert_eq!(
            parse_m3u_referenced_files(&m3u),
            vec![
                "game (disc 1).cue".to_string(),
                "game (disc 2).cue".to_string(),
            ]
        );
    }
}
