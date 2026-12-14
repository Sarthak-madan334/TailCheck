// serde's f64 conversion loses the distinction between an exact zero/one and
// an interior decimal rounded to that boundary. Reject the latter before lowering.
pub(super) fn rounded_boundary(input: &str) -> Option<usize> {
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut quote: Option<(u8, usize)> = None;
    let mut comment = false;
    while i < bytes.len() {
        let b = bytes[i];
        if comment {
            if b == b'\n' {
                comment = false;
            }
            i += 1;
            continue;
        }
        if let Some((q, width)) = quote {
            if q == b'"' && b == b'\\' {
                i = (i + 2).min(bytes.len());
                continue;
            }
            if width == 3 && bytes.get(i..i + 3) == Some(&[q, q, q][..]) {
                quote = None;
                i += 3;
                continue;
            }
            if width == 1 && b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if b == b'#' {
            comment = true;
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            let width = if bytes.get(i..i + 3) == Some(&[b, b, b][..]) {
                3
            } else {
                1
            };
            quote = Some((b, width));
            i += width;
            continue;
        }
        let start = i;
        let first_digit = if b == b'+' || b == b'-' { i + 1 } else { i };
        if bytes.get(first_digit).is_some_and(u8::is_ascii_digit) {
            i = first_digit + 1;
            while bytes.get(i).is_some_and(|c| {
                c.is_ascii_digit() || matches!(*c, b'_' | b'.' | b'e' | b'E' | b'+' | b'-')
            }) {
                i += 1;
            }
            let literal = &input[start..i];
            let cleaned = literal.replace('_', "");
            if (literal.contains('.') || literal.contains('e') || literal.contains('E'))
                && cleaned
                    .parse::<f64>()
                    .is_ok_and(|p| (p == 0.0 || p == 1.0) && !exact_boundary(&cleaned, p))
            {
                return Some(start);
            }
            continue;
        }
        i += 1;
    }
    None
}

fn exact_boundary(literal: &str, value: f64) -> bool {
    let unsigned = literal.trim_start_matches(['+', '-']);
    let (mantissa, exponent) = unsigned.split_once(['e', 'E']).unwrap_or((unsigned, "0"));
    let Ok(exponent) = exponent.parse::<i64>() else {
        return false;
    };
    let fractional = mantissa.split_once('.').map_or(0, |(_, part)| part.len());
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    if value == 0.0 {
        return digits.bytes().all(|b| b == b'0');
    }
    if literal.starts_with('-') {
        return false;
    }
    let Some(one) = digits.bytes().position(|b| b == b'1') else {
        return false;
    };
    digits
        .bytes()
        .enumerate()
        .all(|(i, b)| b == if i == one { b'1' } else { b'0' })
        && (digits.len() - one - 1) as i64 == fractional as i64 - exponent
}

pub(super) fn check_nesting(input: &str, max: usize) -> Result<(), usize> {
    let bytes = input.as_bytes();
    let mut i = 0usize;
    let mut depth = 0usize;
    let mut quote: Option<(u8, usize)> = None;
    let mut comment = false;
    while i < bytes.len() {
        let b = bytes[i];
        if comment {
            if b == 10 {
                comment = false
            }
            i += 1;
            continue;
        }
        if let Some((q, width)) = quote {
            if q == 34 && b == 92 {
                i = (i + 2).min(bytes.len());
                continue;
            }
            if width == 3
                && i + 2 < bytes.len()
                && bytes[i] == q
                && bytes[i + 1] == q
                && bytes[i + 2] == q
            {
                quote = None;
                i += 3;
                continue;
            }
            if width == 1 && b == q {
                quote = None
            }
            i += 1;
            continue;
        }
        match b {
            35 => comment = true,
            34 | 39 => {
                let width = if i + 2 < bytes.len() && bytes[i + 1] == b && bytes[i + 2] == b {
                    3
                } else {
                    1
                };
                quote = Some((b, width));
                i += width;
                continue;
            }
            91 | 123 => {
                depth += 1;
                if depth > max {
                    return Err(i);
                }
            }
            93 | 125 => depth = depth.saturating_sub(1),
            _ => {}
        }
        i += 1
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::check_nesting;

    #[test]
    fn nesting_guard_accepts_boundary_and_rejects_one_more_level() {
        let at_limit = format!("{}0{}", "[".repeat(128), "]".repeat(128));
        assert_eq!(check_nesting(&at_limit, 128), Ok(()));

        let over_limit = format!("{}0{}", "[".repeat(129), "]".repeat(129));
        assert_eq!(check_nesting(&over_limit, 128), Err(128));
    }

    #[test]
    fn nesting_guard_ignores_brackets_in_strings_and_comments() {
        assert_eq!(check_nesting("value=\"[[[\" # [[[", 0), Ok(()));
    }
}
