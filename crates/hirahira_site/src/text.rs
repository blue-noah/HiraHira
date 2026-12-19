//! Small text helpers: escaping, templates, fingerprints and the ways the catalogue's words are
//! written on the page.

use std::fmt::Write as _;

/// The text, safe inside an element or a quoted attribute.
#[must_use]
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(character),
        }
    }
    out
}

/// The template with every `{{name}}` replaced by its value.
///
/// # Panics
///
/// A placeholder has no value, or a value has no placeholder: both are mistakes in the generator,
/// caught by its tests.
#[must_use]
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len() * 2);
    let mut used = vec![false; values.len()];
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after.find("}}").expect("a placeholder is closed with }}");
        let name = &after[..end];
        let index = values
            .iter()
            .position(|(key, _)| *key == name)
            .unwrap_or_else(|| panic!("no value for the placeholder {{{{{name}}}}}"));
        used[index] = true;
        out.push_str(values[index].1);
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    if let Some(index) = used.iter().position(|used| !used) {
        panic!("the value {} has no placeholder", values[index].0);
    }
    out
}

/// A short fingerprint of the content, for addresses that change when the content changes
/// (`?v=…`): the 64-bit FNV-1a hash, in 12 hexadecimal digits. It only needs to tell versions of a
/// file apart, not to resist an attacker.
#[must_use]
pub fn fingerprint(bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    format!("{:012x}", hash >> 16)
}

/// The word with its first letter in capitals: "rengyō" becomes "Rengyō".
#[must_use]
pub fn capitalised(word: &str) -> String {
    let mut characters = word.chars();
    characters.next().map(|first| first.to_uppercase().chain(characters).collect()).unwrap_or_default()
}

/// The name as a file name: lower case, without accents, words joined by hyphens. "Ryū no tama"
/// becomes "ryu-no-tama".
#[must_use]
pub fn slug(name: &str) -> String {
    name.chars()
        .map(|character| match character {
            'ā' | 'Ā' => 'a',
            'ē' | 'Ē' => 'e',
            'ī' | 'Ī' => 'i',
            'ō' | 'Ō' => 'o',
            'ū' | 'Ū' => 'u',
            ' ' => '-',
            other => other.to_ascii_lowercase(),
        })
        .collect()
}

/// A botanical name in italics, except the ranks, the hybrid signs, the cultivar names in quotes and
/// the cultivar groups in brackets: "Narcissus tazetta var. chinensis" becomes `<i>Narcissus
/// tazetta</i> var. <i>chinensis</i>`, and "Brassica oleracea (Acephala Group)" becomes
/// `<i>Brassica oleracea</i> (Acephala Group)`.
#[must_use]
pub fn species(name: &str) -> String {
    let rank = |word: &str| matches!(word, "×" | "var." | "subsp." | "f." | "cv.");
    let mut out = String::new();
    let mut italic = false;
    // Inside a cultivar name, ‘Somei-yoshino’, or a cultivar group, (Acephala Group).
    let mut cultivar = false;
    for (index, word) in name.split(' ').enumerate() {
        cultivar = cultivar || word.starts_with(['‘', '(']);
        let plain = cultivar || rank(word);
        if plain && italic {
            out.push_str("</i>");
            italic = false;
        }
        if index > 0 {
            out.push(' ');
        }
        if !plain && !italic {
            out.push_str("<i>");
            italic = true;
        }
        out.push_str(&escape(word));
        cultivar = cultivar && !word.ends_with(['’', ')']);
    }
    if italic {
        out.push_str("</i>");
    }
    out
}

/// A small number in words, as English prose writes it; larger ones in digits.
#[must_use]
pub fn words(number: u16) -> String {
    const WORDS: [&str; 13] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twelve",
    ];
    WORDS.get(usize::from(number)).map_or_else(|| number.to_string(), |word| (*word).to_owned())
}

/// A number with at most three decimals and no trailing zeros: the coordinates of the SVGs. A
/// negative zero is written as zero.
#[must_use]
pub fn decimal(value: f64) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    let mut out = String::new();
    let _ = write!(out, "{:.3}", if rounded == 0.0 { 0.0 } else { rounded });
    let trimmed = out.trim_end_matches('0').trim_end_matches('.');
    trimmed.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping_covers_text_and_quoted_attributes() {
        assert_eq!(
            escape(r#"<a href="x">Tom & Jerry's</a>"#),
            "&lt;a href=&quot;x&quot;&gt;Tom &amp; Jerry's&lt;/a&gt;"
        );
    }

    #[test]
    fn a_template_takes_every_value_once_or_more() {
        let filled = fill("<p>{{a}} and {{b}}, {{a}}</p>", &[("a", "one"), ("b", "two")]);
        assert_eq!(filled, "<p>one and two, one</p>");
    }

    #[test]
    #[should_panic(expected = "no value for the placeholder {{b}}")]
    fn a_placeholder_without_a_value_is_a_mistake() {
        let _ = fill("{{a}} {{b}}", &[("a", "one")]);
    }

    #[test]
    #[should_panic(expected = "the value b has no placeholder")]
    fn a_value_without_a_placeholder_is_a_mistake() {
        let _ = fill("{{a}}", &[("a", "one"), ("b", "two")]);
    }

    #[test]
    #[should_panic(expected = "a placeholder is closed")]
    fn an_unclosed_placeholder_is_a_mistake() {
        let _ = fill("{{a", &[]);
    }

    #[test]
    fn fingerprints_are_short_stable_and_tell_contents_apart() {
        assert_eq!(fingerprint(b""), "cbf29ce48422");
        assert_eq!(fingerprint(b"a").len(), 12);
        assert_ne!(fingerprint(b"a"), fingerprint(b"b"));
    }

    #[test]
    fn names_are_capitalised_and_turned_into_file_names() {
        assert_eq!(capitalised("rengyō"), "Rengyō");
        assert_eq!(capitalised("ōbai"), "Ōbai");
        assert_eq!(capitalised(""), "");
        assert_eq!(slug("ryū no tama"), "ryu-no-tama");
        assert_eq!(slug("Hanashōbu"), "hanashobu");
        assert_eq!(slug("Āē Ī"), "ae-i");
    }

    #[test]
    fn botanical_names_are_in_italics_except_ranks_and_hybrid_signs() {
        assert_eq!(species("Lespedeza"), "<i>Lespedeza</i>");
        assert_eq!(species("Prunus × yedoensis"), "<i>Prunus</i> × <i>yedoensis</i>");
        assert_eq!(
            species("Narcissus tazetta var. chinensis"),
            "<i>Narcissus tazetta</i> var. <i>chinensis</i>"
        );
        assert_eq!(species("× Hybrid"), "× <i>Hybrid</i>");
        assert_eq!(
            species("Prunus × yedoensis ‘Somei-yoshino’"),
            "<i>Prunus</i> × <i>yedoensis</i> ‘Somei-yoshino’"
        );
        assert_eq!(
            species("Brassica oleracea (Acephala Group)"),
            "<i>Brassica oleracea</i> (Acephala Group)"
        );
        assert_eq!(
            species("Camellia ‘Shishi gashira’ japonica"),
            "<i>Camellia</i> ‘Shishi gashira’ <i>japonica</i>"
        );
        assert_eq!(species("Iris ensata subsp."), "<i>Iris ensata</i> subsp.");
    }

    #[test]
    fn small_numbers_are_written_in_words() {
        assert_eq!(words(6), "six");
        assert_eq!(words(12), "twelve");
        assert_eq!(words(13), "13");
    }

    #[test]
    fn decimals_are_short_and_never_negative_zero() {
        assert_eq!(decimal(1.0), "1");
        assert_eq!(decimal(-0.0001), "0");
        assert_eq!(decimal(0.12345), "0.123");
        assert_eq!(decimal(-2.5), "-2.5");
    }
}
