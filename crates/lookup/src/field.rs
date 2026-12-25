//! Text records `id=17;inn=301234567;name=...;sum=950\n`: take one field out of a line, find a line by a field.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::hash::FastBuild;

/// Parses the whole line into a map, then takes one field: what people usually write.
pub fn by_map(line: &str, key: &str) -> Option<String> {
    let m: HashMap<String, String> = line
        .split(';')
        .filter_map(|f| f.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    m.get(key).cloned()
}

/// Walks over the fields and stops at the right one; nothing is copied.
pub fn by_split<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split(';')
        .filter_map(|f| f.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v)
}

/// Same without building the fields: compare bytes at field starts, jump to the next `;`.
pub fn by_scan<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let mut rest = line;
    loop {
        if let Some(v) = rest.strip_prefix(key).and_then(|r| r.strip_prefix('=')) {
            return Some(v.split(';').next().unwrap_or(v));
        }
        rest = &rest[rest.find(';')? + 1..];
    }
}

/// First position of `pat` at or after `from`: 32 positions per step, comparing the first and the last byte of
/// the pattern at once (Muła's "generic SIMD"), then checking the middle. Text that keeps producing false
/// candidates would make this O(n·m), so after a budget of wasted bytes the linear-time `str::find` takes over.
pub fn find_simd(text: &str, pat: &str, from: usize) -> Option<usize> {
    let mut i = from;
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    {
        use std::arch::x86_64::*;
        let (t, p) = (text.as_bytes(), pat.as_bytes());
        let m = p.len();
        if m >= 2 && t.len() >= m {
            let mut wasted = 0usize;
            // SAFETY: AVX2 is guaranteed by cfg. Both loads read 32 bytes starting at i and at i + m - 1; the loop
            // condition keeps i + m - 1 + 32 <= t.len().
            unsafe {
                let first = _mm256_set1_epi8(p[0] as i8);
                let last = _mm256_set1_epi8(p[m - 1] as i8);
                while i + m + 31 <= t.len() && wasted <= 64 + (i - from) / 4 {
                    let a = _mm256_loadu_si256(t.as_ptr().add(i).cast());
                    let b = _mm256_loadu_si256(t.as_ptr().add(i + m - 1).cast());
                    let eq =
                        _mm256_and_si256(_mm256_cmpeq_epi8(a, first), _mm256_cmpeq_epi8(b, last));
                    let mut mask = _mm256_movemask_epi8(eq) as u32;
                    while mask != 0 {
                        let at = i + mask.trailing_zeros() as usize;
                        if &t[at..at + m] == p {
                            return Some(at);
                        }
                        wasted += m;
                        mask &= mask - 1;
                    }
                    i += 32;
                }
            }
        }
    }
    // Tail, short text, or too many false candidates. `i` may point inside a UTF-8 character.
    while !text.is_char_boundary(i) {
        i -= 1;
    }
    text.get(i..)?.find(pat).map(|p| p + i)
}

/// The line around byte `at`, without the newline.
pub fn line_at(text: &str, at: usize) -> &str {
    let start = text[..at].rfind('\n').map_or(0, |p| p + 1);
    let end = text[at..].find('\n').map_or(text.len(), |p| p + at);
    let line = &text[start..end];
    line.strip_suffix('\r').unwrap_or(line)
}

/// First line where `key` has exactly this value, checking the fields of every line.
pub fn line_by_split<'a>(text: &'a str, key: &str, value: &str) -> Option<&'a str> {
    text.lines().find(|l| by_split(l, key) == Some(value))
}

/// Same, but the whole text is searched as one string for `;key=value` and lines are looked at only on a hit.
pub fn line_by_find<'a>(text: &'a str, key: &str, value: &str) -> Option<&'a str> {
    find_record(text, &format!("{key}={value}"), 0).map(|at| line_at(text, at))
}

/// Next occurrence of `key=value` that is a complete field.
fn find_record(text: &str, pat: &str, mut from: usize) -> Option<usize> {
    let b = text.as_bytes();
    loop {
        let at = find_simd(text, pat, from)?;
        let end = at + pat.len();
        let starts = at == 0 || matches!(b[at - 1], b';' | b'\n');
        if starts && (end == b.len() || matches!(b[end], b';' | b'\n' | b'\r')) {
            return Some(at);
        }
        from = at + 1;
        while !text.is_char_boundary(from) {
            from += 1;
        }
    }
}

/// [`line_by_find`] on several threads. Threads take 256 KiB pieces in order and stop once the best hit lies
/// before the next piece, so the *first* matching line is returned, as in the sequential version.
pub fn line_by_find_par<'a>(
    text: &'a str,
    key: &str,
    value: &str,
    threads: usize,
) -> Option<&'a str> {
    const PIECE: usize = 256 << 10;
    if threads <= 1 || text.len() <= PIECE {
        return line_by_find(text, key, value);
    }
    let pat = format!("{key}={value}");
    let (next, best) = (AtomicUsize::new(0), AtomicUsize::new(usize::MAX));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let start = next.fetch_add(PIECE, Ordering::Relaxed);
                if start >= text.len() || start >= best.load(Ordering::Relaxed) {
                    return;
                }
                // Pieces begin and end at line starts, so no record is cut and none is searched twice.
                let (a, b) = (line_start(text, start), line_start(text, start + PIECE));
                if let Some(at) = find_record(&text[a..b], &pat, 0) {
                    best.fetch_min(a + at, Ordering::Relaxed);
                }
            });
        }
    });
    let at = best.into_inner();
    (at != usize::MAX).then(|| line_at(text, at))
}

/// Start of the first line that begins at or after `at`.
fn line_start(text: &str, at: usize) -> usize {
    if at == 0 || at >= text.len() {
        return at.min(text.len());
    }
    // A newline byte never occurs inside a UTF-8 character, so searching bytes is safe.
    text.as_bytes()[at - 1..]
        .iter()
        .position(|&c| c == b'\n')
        .map_or(text.len(), |p| at + p)
}

/// Value of one field → its line; pays off after a few queries on the same text.
pub struct Index<'a>(HashMap<&'a str, &'a str, FastBuild>);

impl<'a> Index<'a> {
    pub fn new(text: &'a str, key: &str) -> Self {
        let mut m = HashMap::default();
        for l in text.lines() {
            if let Some(v) = by_scan(l, key) {
                m.entry(v).or_insert(l); // the first line wins, as in the scans
            }
        }
        Self(m)
    }

    pub fn get(&self, value: &str) -> Option<&'a str> {
        self.0.get(value).copied()
    }
}

/// Test data: `n` records of about 100 bytes, some with Cyrillic names.
pub fn sample(n: usize, seed: u64) -> String {
    use std::fmt::Write;
    let mut r = lab_core::rng::SplitMix64::new(seed);
    let names = [
        "Анвар савдо",
        "Global trade",
        "Нур текстиль",
        "Oq oltin",
        "Baraka",
    ];
    let mut s = String::with_capacity(n * 110);
    for i in 0..n {
        writeln!(
            s,
            "id={i};date=2026-{:02}-{:02};name={} {};city=Toshkent;inn={};qty={};sum={}",
            r.below(12) + 1,
            r.below(28) + 1,
            names[r.below(5) as usize],
            r.below(100_000),
            300_000_000 + i as u32 * 7,
            r.below(100),
            r.below(10_000_000)
        )
        .expect("writing to a String");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::rng::SplitMix64;

    #[test]
    fn field_methods_agree() {
        let text = sample(500, 1);
        for l in text.lines() {
            for k in ["id", "date", "name", "inn", "sum", "nn", "i", ""] {
                let want = by_split(l, k);
                assert_eq!(by_map(l, k).as_deref(), want);
                assert_eq!(by_scan(l, k), want, "{k} in {l}");
            }
        }
        assert_eq!(by_scan("a=;b=1", "a"), Some(""));
        assert_eq!(by_scan("", "a"), None);
    }

    #[test]
    fn simd_find_equals_std() {
        let mut r = SplitMix64::new(4);
        for _ in 0..4000 {
            let n = r.below(200) as usize;
            let t: String = (0..n)
                .map(|_| ['a', 'b', 'ж'][r.below(3) as usize])
                .collect();
            let m = r.below(6) as usize;
            let p: String = (0..m)
                .map(|_| ['a', 'b', 'ж'][r.below(3) as usize])
                .collect();
            assert_eq!(find_simd(&t, &p, 0), t.find(&p), "{t} / {p}");
        }
        // Worst case for the filter: false candidates everywhere; must switch to the linear search and be right.
        let t = "a".repeat(100_000) + "ba";
        let p = "a".repeat(500) + "ba";
        assert_eq!(find_simd(&t, &p, 0), t.find(&p));
        assert_eq!(find_simd(&t, &("a".repeat(500) + "ca"), 0), None);
    }

    #[test]
    fn record_search_agrees_and_does_not_match_parts() {
        let text = sample(20_000, 2); // ~2 MB: several parallel pieces
        let idx = Index::new(&text, "inn");
        for i in [0u32, 1, 777, 9_999, 19_999, 20_000] {
            let v = (300_000_000 + i * 7).to_string();
            let want = line_by_split(&text, "inn", &v);
            assert_eq!(want.is_some(), i < 20_000);
            assert_eq!(line_by_find(&text, "inn", &v), want);
            assert_eq!(idx.get(&v), want);
            for t in [1, 2, 5] {
                assert_eq!(line_by_find_par(&text, "inn", &v, t), want);
            }
        }
        // Repeated value: the first line must win in every version.
        let q = line_by_split(&text, "qty", "42");
        assert_eq!(line_by_find(&text, "qty", "42"), q);
        assert_eq!(line_by_find_par(&text, "qty", "42", 4), q);
        assert_eq!(
            line_by_find("xinn=5;inn=55\ninn=5", "inn", "5"),
            Some("inn=5")
        );
    }
}
