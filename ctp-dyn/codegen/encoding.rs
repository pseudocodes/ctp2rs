use std::path::Path;

use encoding_rs::GB18030;

/// 读取文本文件并自动识别 UTF-8 / GB18030 编码，同时统一换行为 `\n`
pub fn read_text_auto(path: &Path) -> Result<String, String> {
    let raw = std::fs::read(path)
        .map_err(|e| format!("读取文件 {} 失败: {}", path.display(), e))?;
    Ok(decode_bytes_auto(&raw))
}

pub fn decode_bytes_auto(raw: &[u8]) -> String {
    let stripped = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(raw);
    let decoded = if let Ok(utf8) = std::str::from_utf8(stripped) {
        utf8.to_string()
    } else {
        let (cow, _, _) = GB18030.decode(stripped);
        cow.into_owned()
    };
    if !decoded.contains('\r') {
        decoded
    } else {
        decoded.replace("\r\n", "\n").replace('\r', "\n")
    }
}
