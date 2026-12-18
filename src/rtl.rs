//! Arabic-script shaping + simplified bidi for egui.
//!
//! egui/epaint has NO text shaping: it lays glyphs out left-to-right
//! in logical order. Raw Arabic/Uyghur/Kazakh-Arabic text would
//! render as disconnected letters in reverse — gibberish. So every
//! RTL string is pre-shaped here before it reaches egui:
//!
//! 1. Letters are replaced by their contextual presentation forms
//!    (isolated/final/initial/medial, U+FB50–U+FEFF), including
//!    lam-alef ligatures. The embedded Noto Sans Arabic subset
//!    covers every presentation form.
//! 2. Runs are reordered for visual display: Arabic runs reversed
//!    (after shaping), Latin/digit runs keep internal order, run
//!    order follows the paragraph direction.
//!
//! This is a deliberately small subset of UAX #9 covering what UI
//! strings actually contain (one paragraph, no embeddings, no
//! explicit controls). Verified by unit tests with real
//! Arabic/Uyghur/Kazakh words.

/// Presentation forms per base letter: [isolated, final, initial,
/// medial]. Generated from Unicode decomposition data; a letter
/// with initial/medial forms is dual-joining, with only
/// isolated/final it is right-joining.

pub static FORMS: &[(char, [Option<char>;4])] = &[
    ('\u{621}', [Some('\u{fe80}'), None, None, None]),
    ('\u{622}', [Some('\u{fe81}'), Some('\u{fe82}'), None, None]),
    ('\u{623}', [Some('\u{fe83}'), Some('\u{fe84}'), None, None]),
    ('\u{624}', [Some('\u{fe85}'), Some('\u{fe86}'), None, None]),
    ('\u{625}', [Some('\u{fe87}'), Some('\u{fe88}'), None, None]),
    ('\u{626}', [Some('\u{fe89}'), Some('\u{fe8a}'), Some('\u{fe8b}'), Some('\u{fe8c}')]),
    ('\u{627}', [Some('\u{fe8d}'), Some('\u{fe8e}'), None, None]),
    ('\u{628}', [Some('\u{fe8f}'), Some('\u{fe90}'), Some('\u{fe91}'), Some('\u{fe92}')]),
    ('\u{629}', [Some('\u{fe93}'), Some('\u{fe94}'), None, None]),
    ('\u{62a}', [Some('\u{fe95}'), Some('\u{fe96}'), Some('\u{fe97}'), Some('\u{fe98}')]),
    ('\u{62b}', [Some('\u{fe99}'), Some('\u{fe9a}'), Some('\u{fe9b}'), Some('\u{fe9c}')]),
    ('\u{62c}', [Some('\u{fe9d}'), Some('\u{fe9e}'), Some('\u{fe9f}'), Some('\u{fea0}')]),
    ('\u{62d}', [Some('\u{fea1}'), Some('\u{fea2}'), Some('\u{fea3}'), Some('\u{fea4}')]),
    ('\u{62e}', [Some('\u{fea5}'), Some('\u{fea6}'), Some('\u{fea7}'), Some('\u{fea8}')]),
    ('\u{62f}', [Some('\u{fea9}'), Some('\u{feaa}'), None, None]),
    ('\u{630}', [Some('\u{feab}'), Some('\u{feac}'), None, None]),
    ('\u{631}', [Some('\u{fead}'), Some('\u{feae}'), None, None]),
    ('\u{632}', [Some('\u{feaf}'), Some('\u{feb0}'), None, None]),
    ('\u{633}', [Some('\u{feb1}'), Some('\u{feb2}'), Some('\u{feb3}'), Some('\u{feb4}')]),
    ('\u{634}', [Some('\u{feb5}'), Some('\u{feb6}'), Some('\u{feb7}'), Some('\u{feb8}')]),
    ('\u{635}', [Some('\u{feb9}'), Some('\u{feba}'), Some('\u{febb}'), Some('\u{febc}')]),
    ('\u{636}', [Some('\u{febd}'), Some('\u{febe}'), Some('\u{febf}'), Some('\u{fec0}')]),
    ('\u{637}', [Some('\u{fec1}'), Some('\u{fec2}'), Some('\u{fec3}'), Some('\u{fec4}')]),
    ('\u{638}', [Some('\u{fec5}'), Some('\u{fec6}'), Some('\u{fec7}'), Some('\u{fec8}')]),
    ('\u{639}', [Some('\u{fec9}'), Some('\u{feca}'), Some('\u{fecb}'), Some('\u{fecc}')]),
    ('\u{63a}', [Some('\u{fecd}'), Some('\u{fece}'), Some('\u{fecf}'), Some('\u{fed0}')]),
    ('\u{641}', [Some('\u{fed1}'), Some('\u{fed2}'), Some('\u{fed3}'), Some('\u{fed4}')]),
    ('\u{642}', [Some('\u{fed5}'), Some('\u{fed6}'), Some('\u{fed7}'), Some('\u{fed8}')]),
    ('\u{643}', [Some('\u{fed9}'), Some('\u{feda}'), Some('\u{fedb}'), Some('\u{fedc}')]),
    ('\u{644}', [Some('\u{fedd}'), Some('\u{fede}'), Some('\u{fedf}'), Some('\u{fee0}')]),
    ('\u{645}', [Some('\u{fee1}'), Some('\u{fee2}'), Some('\u{fee3}'), Some('\u{fee4}')]),
    ('\u{646}', [Some('\u{fee5}'), Some('\u{fee6}'), Some('\u{fee7}'), Some('\u{fee8}')]),
    ('\u{647}', [Some('\u{fee9}'), Some('\u{feea}'), Some('\u{feeb}'), Some('\u{feec}')]),
    ('\u{648}', [Some('\u{feed}'), Some('\u{feee}'), None, None]),
    ('\u{649}', [Some('\u{feef}'), Some('\u{fef0}'), Some('\u{fbe8}'), Some('\u{fbe9}')]),
    ('\u{64a}', [Some('\u{fef1}'), Some('\u{fef2}'), Some('\u{fef3}'), Some('\u{fef4}')]),
    ('\u{671}', [Some('\u{fb50}'), Some('\u{fb51}'), None, None]),
    ('\u{677}', [Some('\u{fbdd}'), None, None, None]),
    ('\u{679}', [Some('\u{fb66}'), Some('\u{fb67}'), Some('\u{fb68}'), Some('\u{fb69}')]),
    ('\u{67a}', [Some('\u{fb5e}'), Some('\u{fb5f}'), Some('\u{fb60}'), Some('\u{fb61}')]),
    ('\u{67b}', [Some('\u{fb52}'), Some('\u{fb53}'), Some('\u{fb54}'), Some('\u{fb55}')]),
    ('\u{67e}', [Some('\u{fb56}'), Some('\u{fb57}'), Some('\u{fb58}'), Some('\u{fb59}')]),
    ('\u{67f}', [Some('\u{fb62}'), Some('\u{fb63}'), Some('\u{fb64}'), Some('\u{fb65}')]),
    ('\u{680}', [Some('\u{fb5a}'), Some('\u{fb5b}'), Some('\u{fb5c}'), Some('\u{fb5d}')]),
    ('\u{683}', [Some('\u{fb76}'), Some('\u{fb77}'), Some('\u{fb78}'), Some('\u{fb79}')]),
    ('\u{684}', [Some('\u{fb72}'), Some('\u{fb73}'), Some('\u{fb74}'), Some('\u{fb75}')]),
    ('\u{686}', [Some('\u{fb7a}'), Some('\u{fb7b}'), Some('\u{fb7c}'), Some('\u{fb7d}')]),
    ('\u{687}', [Some('\u{fb7e}'), Some('\u{fb7f}'), Some('\u{fb80}'), Some('\u{fb81}')]),
    ('\u{688}', [Some('\u{fb88}'), Some('\u{fb89}'), None, None]),
    ('\u{68c}', [Some('\u{fb84}'), Some('\u{fb85}'), None, None]),
    ('\u{68d}', [Some('\u{fb82}'), Some('\u{fb83}'), None, None]),
    ('\u{68e}', [Some('\u{fb86}'), Some('\u{fb87}'), None, None]),
    ('\u{691}', [Some('\u{fb8c}'), Some('\u{fb8d}'), None, None]),
    ('\u{698}', [Some('\u{fb8a}'), Some('\u{fb8b}'), None, None]),
    ('\u{6a4}', [Some('\u{fb6a}'), Some('\u{fb6b}'), Some('\u{fb6c}'), Some('\u{fb6d}')]),
    ('\u{6a6}', [Some('\u{fb6e}'), Some('\u{fb6f}'), Some('\u{fb70}'), Some('\u{fb71}')]),
    ('\u{6a9}', [Some('\u{fb8e}'), Some('\u{fb8f}'), Some('\u{fb90}'), Some('\u{fb91}')]),
    ('\u{6ad}', [Some('\u{fbd3}'), Some('\u{fbd4}'), Some('\u{fbd5}'), Some('\u{fbd6}')]),
    ('\u{6af}', [Some('\u{fb92}'), Some('\u{fb93}'), Some('\u{fb94}'), Some('\u{fb95}')]),
    ('\u{6b1}', [Some('\u{fb9a}'), Some('\u{fb9b}'), Some('\u{fb9c}'), Some('\u{fb9d}')]),
    ('\u{6b3}', [Some('\u{fb96}'), Some('\u{fb97}'), Some('\u{fb98}'), Some('\u{fb99}')]),
    ('\u{6ba}', [Some('\u{fb9e}'), Some('\u{fb9f}'), None, None]),
    ('\u{6bb}', [Some('\u{fba0}'), Some('\u{fba1}'), Some('\u{fba2}'), Some('\u{fba3}')]),
    ('\u{6be}', [Some('\u{fbaa}'), Some('\u{fbab}'), Some('\u{fbac}'), Some('\u{fbad}')]),
    ('\u{6c0}', [Some('\u{fba4}'), Some('\u{fba5}'), None, None]),
    ('\u{6c1}', [Some('\u{fba6}'), Some('\u{fba7}'), Some('\u{fba8}'), Some('\u{fba9}')]),
    ('\u{6c5}', [Some('\u{fbe0}'), Some('\u{fbe1}'), None, None]),
    ('\u{6c6}', [Some('\u{fbd9}'), Some('\u{fbda}'), None, None]),
    ('\u{6c7}', [Some('\u{fbd7}'), Some('\u{fbd8}'), None, None]),
    ('\u{6c8}', [Some('\u{fbdb}'), Some('\u{fbdc}'), None, None]),
    ('\u{6c9}', [Some('\u{fbe2}'), Some('\u{fbe3}'), None, None]),
    ('\u{6cb}', [Some('\u{fbde}'), Some('\u{fbdf}'), None, None]),
    ('\u{6cc}', [Some('\u{fbfc}'), Some('\u{fbfd}'), Some('\u{fbfe}'), Some('\u{fbff}')]),
    ('\u{6d0}', [Some('\u{fbe4}'), Some('\u{fbe5}'), Some('\u{fbe6}'), Some('\u{fbe7}')]),
    ('\u{6d2}', [Some('\u{fbae}'), Some('\u{fbaf}'), None, None]),
    ('\u{6d3}', [Some('\u{fbb0}'), Some('\u{fbb1}'), None, None]),
];

fn forms_of(c: char) -> Option<[Option<char>; 4]> {
    // U+06D5 (ە, Uyghur/Kazakh "e") has no presentation forms in
    // Unicode; it is right-joining and shaped like heh, so borrow
    // heh's forms — otherwise every word containing ە would show a
    // visible break.
    let c = if c == '\u{6d5}' { '\u{647}' } else { c };
    FORMS.iter().find(|(b, _)| *b == c).map(|(_, f)| *f)
}

/// Dual-joining: connects to both neighbours (has initial/medial).
fn joins_forward(c: char) -> bool {
    // U+06D5 borrows heh's forms for display but is right-joining
    // only — it never connects to the following letter.
    if c == '\u{6d5}' {
        return false;
    }
    forms_of(c).map(|f| f[2].is_some()).unwrap_or(false)
}

/// Connects to the previous letter (has a final form).
fn joins_backward(c: char) -> bool {
    forms_of(c).map(|f| f[1].is_some()).unwrap_or(false)
}

pub fn is_arabic(c: char) -> bool {
    matches!(c,
        '\u{600}'..='\u{6ff}' | '\u{750}'..='\u{77f}' | '\u{8a0}'..='\u{8ff}'
        | '\u{fb50}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}')
}

fn is_arabic_letter(c: char) -> bool {
    is_arabic(c) && !c.is_numeric()
}

/// Combining marks (harakat etc.) are transparent for joining.
fn is_mark(c: char) -> bool {
    matches!(c, '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{6d6}'..='\u{6ed}')
}

/// Lam-alef ligatures: (alef variant) -> (isolated, final).
fn lam_alef(alef: char) -> Option<(char, char)> {
    Some(match alef {
        '\u{622}' => ('\u{fef5}', '\u{fef6}'),
        '\u{623}' => ('\u{fef7}', '\u{fef8}'),
        '\u{625}' => ('\u{fef9}', '\u{fefa}'),
        '\u{627}' => ('\u{fefb}', '\u{fefc}'),
        _ => return None,
    })
}

/// Shape one Arabic run (logical order in, logical order out with
/// presentation forms substituted). Reversal happens in `visual`.
fn shape_run(chars: &[char]) -> Vec<char> {
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if is_mark(c) {
            out.push(c);
            i += 1;
            continue;
        }
        // Previous/next real letters, skipping marks.
        let prev = chars[..i].iter().rev().find(|p| !is_mark(**p));
        let next = chars[i + 1..].iter().find(|n| !is_mark(**n));
        let join_prev = prev.map(|p| joins_forward(*p)).unwrap_or(false)
            && joins_backward(c);
        // Lam-alef: لا and variants collapse to one glyph.
        if c == '\u{644}' {
            if let Some(n) = next {
                if let Some((iso, fin)) = lam_alef(*n) {
                    out.push(if join_prev { fin } else { iso });
                    // Skip the alef (and marks between, rare).
                    i += 1;
                    while i < chars.len() && is_mark(chars[i]) {
                        i += 1;
                    }
                    i += 1; // the alef itself
                    continue;
                }
            }
        }
        let join_next = joins_forward(c)
            && next.map(|n| joins_backward(*n)).unwrap_or(false);
        let form = match (join_prev, join_next) {
            (true, true) => 3,  // medial
            (true, false) => 1, // final
            (false, true) => 2, // initial
            (false, false) => 0,
        };
        match forms_of(c) {
            Some(forms) => out.push(
                forms[form]
                    .or(forms[0])
                    .unwrap_or(c),
            ),
            None => out.push(c),
        }
        i += 1;
    }
    out
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum RunKind {
    Rtl,
    Ltr,
    Neutral,
}

fn kind_of(c: char) -> RunKind {
    if is_arabic_letter(c) {
        RunKind::Rtl
    } else if c.is_alphanumeric() {
        // Latin/Cyrillic/CJK letters and all digits (incl.
        // Arabic-Indic) keep internal LTR order.
        RunKind::Ltr
    } else {
        RunKind::Neutral
    }
}

fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        _ => c,
    }
}

/// Convert a logical-order string to visual order for egui.
/// `base_rtl` is the paragraph direction (true for ar/ug/kk-Arabic
/// UI). Strings without Arabic are returned unchanged.
pub fn visual(text: &str, base_rtl: bool) -> String {
    if !text.chars().any(is_arabic_letter) {
        return text.to_string();
    }
    // Split into runs; neutrals attach to the preceding run, or to
    // the base direction at string start. A neutral between two
    // runs of the same kind joins them (handled by attachment +
    // later merge).
    let mut runs: Vec<(RunKind, Vec<char>)> = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut idx = 0;
    while idx < chars.len() {
        let c = chars[idx];
        // {placeholder} tokens stay intact LTR runs — mirroring
        // their braces would break template substitution.
        if c == '{' {
            if let Some(end) = chars[idx..].iter().position(|x| *x == '}') {
                let token: Vec<char> = chars[idx..=idx + end].to_vec();
                if token[1..token.len() - 1]
                    .iter()
                    .all(|x| x.is_ascii_alphabetic() || *x == '_')
                {
                    runs.push((RunKind::Ltr, token));
                    idx += end + 1;
                    continue;
                }
            }
        }
        idx += 1;
        let k = kind_of(c);
        match runs.last_mut() {
            Some((lk, chars)) if *lk == k => {
                chars.push(c);
            }
            _ => runs.push((k, vec![c])),
        }
    }
    // Neutral runs take the surrounding kind when both sides agree,
    // otherwise the paragraph base direction (UAX #9 N1/N2 lite).
    // This keeps the space between "DroidNest" and following Arabic
    // between them visually instead of glued to the wrong side.
    let base = if base_rtl { RunKind::Rtl } else { RunKind::Ltr };
    for i in 0..runs.len() {
        if runs[i].0 == RunKind::Neutral {
            let prev = if i > 0 { Some(runs[i - 1].0) } else { None };
            let next = runs.get(i + 1).map(|r| r.0);
            runs[i].0 = match (prev, next) {
                (Some(a), Some(b)) if a == b && a != RunKind::Neutral => a,
                _ => base,
            };
        }
    }
    // Merge adjacent same-kind runs (neutral bridges).
    let mut merged: Vec<(RunKind, Vec<char>)> = Vec::new();
    for (k, chars) in runs {
        match merged.last_mut() {
            Some((lk, lchars)) if *lk == k => lchars.extend(chars),
            _ => merged.push((k, chars)),
        }
    }
    if base_rtl {
        merged.reverse();
    }
    let mut out = String::new();
    for (k, chars) in merged {
        match k {
            RunKind::Rtl => {
                // Shape, mirror brackets, then reverse for display.
                let shaped = shape_run(&chars);
                for c in shaped.into_iter().rev() {
                    out.push(mirror(c));
                }
            }
            _ => out.extend(chars),
        }
    }
    out
}

/// True if the string contains Arabic-script letters (used to
/// right-align mixed content like language names).
pub fn has_arabic(text: &str) -> bool {
    text.chars().any(is_arabic_letter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_word_shapes_and_reverses() {
        // سلام = seen-lam-alef-meem. Lam-alef ligature (final form
        // after seen), seen initial, meem isolated. Visual order:
        // meem, lam-alef-final, seen-initial.
        let v = visual("سلام", true);
        assert_eq!(v, "\u{fee1}\u{fefc}\u{feb3}");
    }

    #[test]
    fn uyghur_word_joins() {
        // ياخشى = ya-alef-kha-sheen-ya (Uyghur "good").
        // Logical: 064A 0627 062E 0634 0649
        // Forms: ya initial, alef final, kha initial, sheen medial,
        // ya(0649) final. Visual = reverse.
        let v = visual("\u{64a}\u{627}\u{62e}\u{634}\u{649}", true);
        assert_eq!(v, "\u{fef0}\u{feb8}\u{fea7}\u{fe8e}\u{fef3}");
    }

    #[test]
    fn uyghur_e_borrows_heh_forms() {
        // كەل = kaf + ە + lam: kaf initial, ە final (heh final
        // form), lam isolated. No break before ە.
        let v = visual("\u{643}\u{6d5}\u{644}", true);
        assert_eq!(v, "\u{fedd}\u{feea}\u{fedb}");
    }

    #[test]
    fn kazakh_arabic_word() {
        // قازاق = qaf-alef-zain-alef-qaf (Kazakh in Arabic script).
        // qaf initial, alef final, zain isolated, alef isolated,
        // qaf isolated. Visual reverse.
        let v = visual("\u{642}\u{627}\u{632}\u{627}\u{642}", true);
        assert_eq!(v, "\u{fed5}\u{fe8d}\u{feaf}\u{fe8e}\u{fed7}");
    }

    #[test]
    fn mixed_rtl_with_number_and_latin() {
        // "الإصدار 1.0.0" in RTL paragraph: number stays readable
        // and lands left of the Arabic word visually.
        let v = visual("الإصدار 1.0.0", true);
        assert!(v.starts_with("1.0.0"), "{v:?}");
        assert!(v.ends_with('\u{fe8d}'), "{v:?}"); // alef initial at right end... 
    }

    #[test]
    fn latin_unchanged() {
        assert_eq!(visual("DroidNest v1.0.0", false), "DroidNest v1.0.0");
        assert_eq!(visual("Привет", true), "Привет");
    }

    #[test]
    fn brackets_mirror_in_rtl() {
        let v = visual("(سلام)", true);
        assert!(v.starts_with('(') && v.ends_with(')'), "{v:?}");
    }
}

