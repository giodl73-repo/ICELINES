//! Bio filter syntax and season age calculation.

/// Bio atom — a single typed bio constraint extracted from a filter
/// expression. Returned by [`try_parse_bio_atom`].
#[derive(Debug, Clone, PartialEq)]
pub enum BioAtom {
    AgeMin(u32),
    AgeMax(u32),
    DraftMin(u16),
    DraftMax(u16),
    HeightMin(u32),
    HeightMax(u32),
    WeightMin(u32),
    WeightMax(u32),
    Country(String),
    Shoots(String),
}

/// Try to parse a single filter atom (no AND/OR/NOT/parens) as a bio
/// term. Returns `Some(Vec<BioAtom>)` when the key matches a bio
/// field — equality on numeric keys emits both bounds. Returns
/// `None` for unrecognized keys; callers route those to the StatId
/// catalog parser.
///
/// Recognized syntaxes:
/// ```text
///   age>=22        AgeMin(22)
///   age<=28        AgeMax(28)
///   age=24         AgeMin(24) + AgeMax(24)
///   draft>=2020    DraftMin(2020)
///   height>=72     HeightMin(72)
///   weight<=200    WeightMax(200)
///   country=CAN    Country("CAN")
///   shoots=L       Shoots("L")
/// ```
pub fn try_parse_bio_atom(s: &str) -> Option<Vec<BioAtom>> {
    let t = s.trim();
    let (key, op, val) = if let Some((k, v)) = t.split_once(">=") {
        (k.trim(), ">=", v.trim())
    } else if let Some((k, v)) = t.split_once("<=") {
        (k.trim(), "<=", v.trim())
    } else if let Some((k, v)) = t.split_once('=') {
        (k.trim(), "=", v.trim())
    } else {
        return None;
    };
    let key_norm = key.to_ascii_lowercase().replace('_', "-");

    let numeric: Option<&str> = match key_norm.as_str() {
        "age" => Some("age"),
        "draft" | "draft-year" | "draft-yr" => Some("draft"),
        "height" | "ht" => Some("height"),
        "weight" | "wt" => Some("weight"),
        _ => None,
    };
    if let Some(kind) = numeric {
        let n: u32 = val.parse().ok()?;
        let n_u16: u16 = val.parse().ok().unwrap_or(0);
        let mut out = Vec::new();
        match (kind, op) {
            ("age", ">=") => out.push(BioAtom::AgeMin(n)),
            ("age", "<=") => out.push(BioAtom::AgeMax(n)),
            ("age", "=") => {
                out.push(BioAtom::AgeMin(n));
                out.push(BioAtom::AgeMax(n));
            }
            ("draft", ">=") => out.push(BioAtom::DraftMin(n_u16)),
            ("draft", "<=") => out.push(BioAtom::DraftMax(n_u16)),
            ("draft", "=") => {
                out.push(BioAtom::DraftMin(n_u16));
                out.push(BioAtom::DraftMax(n_u16));
            }
            ("height", ">=") => out.push(BioAtom::HeightMin(n)),
            ("height", "<=") => out.push(BioAtom::HeightMax(n)),
            ("height", "=") => {
                out.push(BioAtom::HeightMin(n));
                out.push(BioAtom::HeightMax(n));
            }
            ("weight", ">=") => out.push(BioAtom::WeightMin(n)),
            ("weight", "<=") => out.push(BioAtom::WeightMax(n)),
            ("weight", "=") => {
                out.push(BioAtom::WeightMin(n));
                out.push(BioAtom::WeightMax(n));
            }
            _ => return None,
        }
        return Some(out);
    }
    if op != "=" {
        return None;
    }
    match key_norm.as_str() {
        "country" | "nation" | "nationality" => {
            Some(vec![BioAtom::Country(val.to_ascii_uppercase())])
        }
        "shoots" | "hand" | "catches" => Some(vec![BioAtom::Shoots(val.to_ascii_uppercase())]),
        _ => None,
    }
}

/// Split a filter string on top-level " AND " (case-insensitive),
/// honoring paren depth. Returns `None` when the string contains
/// `OR` / `NOT` or unbalanced parens — the caller should fall back
/// to passing the whole expression to the catalog parser.
pub fn split_top_level_and(s: &str) -> Option<Vec<String>> {
    let upper = s.to_ascii_uppercase();
    let has_or = upper.split_whitespace().any(|w| w == "OR");
    let has_not = upper.split_whitespace().any(|w| w == "NOT");
    if has_or || has_not {
        return None;
    }
    let mut depth = 0i32;
    let mut pieces: Vec<String> = Vec::new();
    let mut cur = String::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c == '(' {
            depth += 1;
            cur.push(c);
            i += 1;
            continue;
        }
        if c == ')' {
            depth -= 1;
            if depth < 0 {
                return None;
            }
            cur.push(c);
            i += 1;
            continue;
        }
        if depth == 0 && (c == ' ' || c == '\t') {
            let rest = &s[i..];
            let rest_upper = rest.to_ascii_uppercase();
            let trimmed = rest_upper.trim_start();
            if trimmed.starts_with("AND ") || trimmed.starts_with("AND\t") {
                let lead_ws = rest.len() - rest.trim_start().len();
                i += lead_ws + 3; // "AND" = 3 chars
                while i < bytes.len() && (bytes[i] as char).is_whitespace() {
                    i += 1;
                }
                if !cur.trim().is_empty() {
                    pieces.push(cur.trim().to_owned());
                }
                cur.clear();
                continue;
            }
        }
        cur.push(c);
        i += 1;
    }
    if depth != 0 {
        return None;
    }
    if !cur.trim().is_empty() {
        pieces.push(cur.trim().to_owned());
    }
    Some(pieces)
}

/// Compute a player's stats-convention age for the given season.
/// Reference date: end of January 31 of the season's second year
/// (Hockey-Reference's convention; different from NHL's Sept 15
/// contract cutoff). Returns None when the bio's birth date is
/// missing or unparsable.
pub fn compute_age(birth_date: &str, season: u32) -> Option<u32> {
    let parts: Vec<&str> = birth_date.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let by: i32 = parts[0].parse().ok()?;
    let bm: i32 = parts[1].parse().ok()?;
    let bd: i32 = parts[2].parse().ok()?;
    let season_end_year: i32 = (season % 10_000) as i32;
    let mut age = season_end_year - by;
    if (bm, bd) > (1, 31) {
        age -= 1;
    }
    if !(0..=60).contains(&age) {
        return None;
    }
    Some(age as u32)
}

/// Pre-extract bio atoms from each raw filter string's top-level AND
/// chain. Returns `(extracted_bio, stat_residue)`. Filter strings
/// that contain OR/NOT or that fail to split go through entirely as
/// stat residue (the catalog parser will handle or reject them).
///
/// Wave 11 #070 — when a piece is fully wrapped in a single pair of
/// outer parens (e.g. user typed `(age<=24 AND p>=10)`), strip the
/// parens and recurse into the inner expression. Without this, the
/// catalog parser sees `age` as an unknown stat-key and the filter
/// fails outright. World-class flexibility means the user shouldn't
/// have to know that `(...)` wrapping inhibits bio extraction.
pub fn extract_bio(raw_filters: &[String]) -> (Vec<BioAtom>, Vec<String>) {
    let mut bio: Vec<BioAtom> = Vec::new();
    let mut stat: Vec<String> = Vec::with_capacity(raw_filters.len());
    for raw in raw_filters {
        // An empty/whitespace-only `--filter ""` must round-trip into
        // the residue so the downstream parser surfaces EmptyInput
        // instead of silently being treated as no filter. Without
        // this, `split_top_level_and("")` produces zero pieces and
        // the input vanishes — likely a user shell-quoting bug.
        if raw.trim().is_empty() {
            stat.push(raw.clone());
            continue;
        }
        extract_bio_into(raw, &mut bio, &mut stat);
    }
    (bio, stat)
}

/// Recursive worker for `extract_bio`. Pulls bio atoms out of `raw`
/// into `bio`; pushes any stat residue into `stat` (joined back with
/// AND if multiple pieces survive).
fn extract_bio_into(raw: &str, bio: &mut Vec<BioAtom>, stat: &mut Vec<String>) {
    match split_top_level_and(raw) {
        Some(pieces) => {
            let mut stat_pieces: Vec<String> = Vec::new();
            for p in pieces {
                if let Some(atoms) = try_parse_bio_atom(&p) {
                    bio.extend(atoms);
                    continue;
                }
                // Wave 11 #070 — peel a single outer pair of parens
                // and try again. Only one level so we don't strip
                // semantic groups like `((A OR B) AND C)`.
                if let Some(inner) = peel_outer_parens(&p) {
                    let mut inner_bio: Vec<BioAtom> = Vec::new();
                    let mut inner_stat: Vec<String> = Vec::new();
                    extract_bio_into(inner, &mut inner_bio, &mut inner_stat);
                    if !inner_bio.is_empty() {
                        bio.extend(inner_bio);
                        // If everything inside was bio, drop the
                        // (now-empty) wrapper. If exactly one stat
                        // piece survived, drop the parens (they're
                        // semantically a no-op around a single atom).
                        // For multiple residue pieces, preserve the
                        // grouping in case they later participate in
                        // an OR — though OR fallback already passes
                        // the whole expr through verbatim, so this
                        // only matters for AND-chain reconstruction.
                        match inner_stat.len() {
                            0 => {}
                            1 => stat_pieces.push(inner_stat.into_iter().next().unwrap()),
                            _ => stat_pieces.push(format!("({})", inner_stat.join(" AND "))),
                        }
                        continue;
                    }
                }
                stat_pieces.push(p);
            }
            if !stat_pieces.is_empty() {
                stat.push(stat_pieces.join(" AND "));
            }
        }
        None => stat.push(raw.to_owned()),
    }
}

/// If `s` is `(X)` where the parens are paren-balanced and form a
/// single outer group, return `Some(X)`. Else `None`. Used by
/// `extract_bio` to peel a single user-typed paren wrapper.
fn peel_outer_parens(s: &str) -> Option<&str> {
    let t = s.trim();
    if !t.starts_with('(') || !t.ends_with(')') {
        return None;
    }
    // Verify the opening paren matches the closing one (i.e. the
    // outer parens form ONE group, not two). For `(A) AND (B)` the
    // opening at index 0 closes before the end — depth hits 0 mid-
    // string, so we must NOT peel.
    let mut depth = 0i32;
    let chars: Vec<char> = t.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c == '(' {
            depth += 1;
        } else if c == ')' {
            depth -= 1;
            if depth == 0 && i != chars.len() - 1 {
                return None;
            }
            if depth < 0 {
                return None;
            }
        }
    }
    if depth != 0 {
        return None;
    }
    Some(&t[1..t.len() - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── peel_outer_parens (the helper) ──────────────────────────

    /// Wave 11 #070 — basic peel.
    #[test]
    fn l0_peel_outer_parens_basic() {
        assert_eq!(peel_outer_parens("(g>=10)"), Some("g>=10"));
    }

    /// peel only when the outer parens form a single group.
    /// `(A) AND (B)` must not peel — that would change semantics
    /// (would fuse into `A) AND (B`, which is grammar garbage).
    #[test]
    fn l0_peel_outer_parens_two_groups_not_peeled() {
        assert_eq!(peel_outer_parens("(A) AND (B)"), None);
    }

    /// `(((g>=10)))` peels one level → `((g>=10))`. The recursive
    /// caller will keep peeling.
    #[test]
    fn l0_peel_outer_parens_nested_peel_one_level() {
        assert_eq!(peel_outer_parens("(((g>=10)))"), Some("((g>=10))"));
    }

    /// No outer parens — return None.
    #[test]
    fn l0_peel_outer_parens_no_parens() {
        assert_eq!(peel_outer_parens("g>=10"), None);
        assert_eq!(peel_outer_parens("(g>=10"), None);
        assert_eq!(peel_outer_parens("g>=10)"), None);
    }
}
