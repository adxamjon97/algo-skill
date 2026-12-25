//! All occurrences (overlapping) of a pattern in a text: naive O(n·m), KMP O(n + m), Z-function O(n + m),
//! Rabin–Karp O(n + m) expected, and the standard library's `str::find` (Two-Way) for reference.
//! cp-algorithms: «Prefix function — Knuth–Morris–Pratt», «Z-function», «Rabin–Karp».

/// π[i] = length of the longest proper prefix of s[..=i] that is also its suffix.
pub fn prefix_function(s: &[u8]) -> Vec<usize> {
    let mut pi = vec![0; s.len()];
    for i in 1..s.len() {
        let mut k = pi[i - 1];
        while k > 0 && s[i] != s[k] {
            k = pi[k - 1];
        }
        if s[i] == s[k] {
            k += 1;
        }
        pi[i] = k;
    }
    pi
}

/// z[i] = length of the longest common prefix of s and s[i..] (z[0] = 0).
pub fn z_function<T: PartialEq>(s: &[T]) -> Vec<usize> {
    let n = s.len();
    let mut z = vec![0; n];
    let (mut l, mut r) = (0, 0);
    for i in 1..n {
        if i < r {
            z[i] = (r - i).min(z[i - l]);
        }
        while i + z[i] < n && s[z[i]] == s[i + z[i]] {
            z[i] += 1;
        }
        if i + z[i] > r {
            (l, r) = (i, i + z[i]);
        }
    }
    z
}

pub fn find_naive(text: &[u8], pat: &[u8]) -> Vec<usize> {
    if pat.is_empty() || pat.len() > text.len() {
        return Vec::new();
    }
    (0..=text.len() - pat.len())
        .filter(|&i| &text[i..i + pat.len()] == pat)
        .collect()
}

/// KMP: never moves backwards in the text, so the worst case (aaaa…a against aa…ab) stays O(n + m).
pub fn find_kmp(text: &[u8], pat: &[u8]) -> Vec<usize> {
    let mut out = Vec::new();
    if pat.is_empty() {
        return out;
    }
    let pi = prefix_function(pat);
    let mut k = 0;
    for (i, &c) in text.iter().enumerate() {
        while k > 0 && c != pat[k] {
            k = pi[k - 1];
        }
        if c == pat[k] {
            k += 1;
        }
        if k == pat.len() {
            out.push(i + 1 - k);
            k = pi[k - 1];
        }
    }
    out
}

/// Z-function of pat + separator + text; the separator (256) is outside the byte range.
pub fn find_z(text: &[u8], pat: &[u8]) -> Vec<usize> {
    if pat.is_empty() {
        return Vec::new();
    }
    let s: Vec<u16> = pat
        .iter()
        .map(|&b| b as u16)
        .chain(std::iter::once(256))
        .chain(text.iter().map(|&b| b as u16))
        .collect();
    let z = z_function(&s);
    let m = pat.len();
    (m + 1..s.len())
        .filter(|&i| z[i] >= m)
        .map(|i| i - m - 1)
        .collect()
}

const MERSENNE: u64 = (1 << 61) - 1;

fn mul_m61(a: u64, b: u64) -> u64 {
    let p = a as u128 * b as u128;
    let r = ((p & MERSENNE as u128) + (p >> 61)) as u64;
    if r >= MERSENNE {
        r - MERSENNE
    } else {
        r
    }
}

fn reduce_once(x: u64) -> u64 {
    if x >= MERSENNE {
        x - MERSENNE
    } else {
        x
    }
}

/// Rabin–Karp with a rolling hash mod 2⁶¹ − 1. Every hash hit is **checked byte by byte**, so a collision
/// (accidental or crafted by an attacker who knows the base) costs time, never a wrong answer.
pub fn find_rabin_karp(text: &[u8], pat: &[u8], base: u64) -> Vec<usize> {
    let (n, m) = (text.len(), pat.len());
    if m == 0 || m > n {
        return Vec::new();
    }
    let base = base % MERSENNE;
    let h = |s: &[u8]| {
        s.iter()
            .fold(0u64, |h, &c| reduce_once(mul_m61(h, base) + c as u64 + 1))
    };
    let hp = h(pat);
    let mut top = 1u64; // base^(m−1)
    for _ in 1..m {
        top = mul_m61(top, base);
    }
    let mut ht = h(&text[..m]);
    let mut out = Vec::new();
    for i in 0..=n - m {
        if ht == hp && &text[i..i + m] == pat {
            out.push(i);
        }
        if i + m < n {
            // both values < 2⁶¹ − 1, so one conditional subtraction replaces `%` (no 64-bit division per byte)
            let drop = mul_m61(text[i] as u64 + 1, top);
            ht = reduce_once(ht + MERSENNE - drop);
            ht = reduce_once(mul_m61(ht, base) + text[i + m] as u64 + 1);
        }
    }
    out
}

/// The standard library (Two-Way on &str), stepping one byte after each hit to get overlapping matches.
pub fn find_std(text: &str, pat: &str) -> Vec<usize> {
    let mut out = Vec::new();
    if pat.is_empty() {
        return out;
    }
    let mut from = 0;
    while let Some(p) = text[from..].find(pat) {
        out.push(from + p);
        from += p + 1;
        if from > text.len() {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_and_z() {
        assert_eq!(prefix_function(b"abacaba"), vec![0, 0, 1, 0, 1, 2, 3]);
        assert_eq!(z_function(b"aaabaab"), vec![0, 2, 1, 0, 2, 1, 0]);
    }

    #[test]
    fn all_methods_agree() {
        let mut r = lab_core::rng::SplitMix64::new(3);
        for _ in 0..300 {
            let n = (r.next_u64() % 200) as usize;
            let m = 1 + (r.next_u64() % 6) as usize;
            let alpha = 1 + (r.next_u64() % 3) as u8; // small alphabets: many overlaps
            let text: Vec<u8> = (0..n)
                .map(|_| b'a' + (r.next_u64() % alpha as u64) as u8)
                .collect();
            let pat: Vec<u8> = (0..m)
                .map(|_| b'a' + (r.next_u64() % alpha as u64) as u8)
                .collect();
            let want = find_naive(&text, &pat);
            assert_eq!(find_kmp(&text, &pat), want);
            assert_eq!(find_z(&text, &pat), want);
            assert_eq!(find_rabin_karp(&text, &pat, 131), want);
            assert_eq!(find_rabin_karp(&text, &pat, 1), want); // base 1: hash = byte sum, many collisions, still right
            let (t, p) = (
                std::str::from_utf8(&text).unwrap(),
                std::str::from_utf8(&pat).unwrap(),
            );
            assert_eq!(find_std(t, p), want);
        }
    }
}
