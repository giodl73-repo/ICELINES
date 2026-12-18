//! Repeated filter parameters on the query wire interface.

/// Pull every `filter=...` occurrence out of a raw URL query string,
/// preserving order. Empty values are dropped.
///
/// Repeated filters are a platform query contract, not a web-handler detail:
/// repeated keys compose as top-level AND constraints.
pub fn parse_filters_from_query(qs: &str) -> Vec<String> {
    qs.split('&')
        .filter_map(|pair| {
            let (key, value) = pair.split_once('=')?;
            if key != "filter" {
                return None;
            }
            let decoded = url_decode_form_value(value);
            if decoded.is_empty() {
                None
            } else {
                Some(decoded)
            }
        })
        .collect()
}

fn url_decode_form_value(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            other => {
                out.push(other);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_default()
}
