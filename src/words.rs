/// Tokenize input into words, matching the C MegaHAL make_words + boundary logic.
///
/// Words alternate between alphanumeric sequences and non-alphanumeric sequences
/// (punctuation/whitespace). Apostrophes within alpha sequences are kept together.
/// If the last token is alphanumeric, a "." is appended.
pub fn make_words(input: &str) -> Vec<String> {
    let input = input.trim();
    if input.is_empty() {
        return Vec::new();
    }

    let chars: Vec<char> = input.chars().collect();
    let mut words = Vec::new();
    let mut start = 0;

    for i in 1..=chars.len() {
        if i == chars.len() || boundary(&chars, i) {
            let word: String = chars[start..i].iter().collect();
            words.push(word);
            start = i;
        }
    }

    if words.is_empty() {
        return words;
    }

    // If the last word is alphanumeric, append a period
    let last = words.last().unwrap();
    let last_char = last.chars().next().unwrap_or('.');
    if last_char.is_alphanumeric() {
        words.push(".".to_string());
    } else {
        // If the last token doesn't end with sentence-ending punctuation, replace with "."
        let end_char = last.chars().last().unwrap_or(' ');
        if !".!?".contains(end_char) {
            let len = words.len();
            words[len - 1] = ".".to_string();
        }
    }

    words
}

/// Determine if a word boundary exists at the given position.
/// This is a faithful port of the C boundary() function.
fn boundary(chars: &[char], position: usize) -> bool {
    if position == 0 {
        return false;
    }
    if position >= chars.len() {
        return true;
    }

    let curr = chars[position];
    let prev = chars[position - 1];

    // Apostrophe between two alpha chars is not a boundary
    if curr == '\''
        && position > 0
        && position + 1 < chars.len()
        && chars[position - 1].is_alphabetic()
        && chars[position + 1].is_alphabetic()
    {
        return false;
    }

    // Character after apostrophe between alpha chars is not a boundary
    if position > 1
        && chars[position - 1] == '\''
        && chars[position - 2].is_alphabetic()
        && curr.is_alphabetic()
    {
        return false;
    }

    // Alpha after non-alpha
    if curr.is_alphabetic() && !prev.is_alphabetic() {
        return true;
    }

    // Non-alpha after alpha
    if !curr.is_alphabetic() && prev.is_alphabetic() {
        return true;
    }

    // Digit boundary
    if curr.is_ascii_digit() != prev.is_ascii_digit() {
        return true;
    }

    false
}

/// Convert a string to uppercase.
pub fn upper(s: &str) -> String {
    s.to_uppercase()
}

/// Capitalize a string: uppercase first letter and after sentence-ending punctuation.
/// Works with full Unicode (å, ä, ö, etc.).
pub fn capitalize(s: &str) -> String {
    let lower = s.to_lowercase();
    let mut result = String::with_capacity(lower.len());
    let mut start = true;
    let mut prev_was_sentence_end = false;

    for c in lower.chars() {
        if c.is_alphabetic() {
            if start {
                for u in c.to_uppercase() {
                    result.push(u);
                }
            } else {
                result.push(c);
            }
            start = false;
            prev_was_sentence_end = false;
        } else {
            if prev_was_sentence_end && c.is_whitespace() {
                start = true;
            }
            prev_was_sentence_end = "!.?".contains(c);
            result.push(c);
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_make_words_simple() {
        let words = make_words("Hello world");
        // Should produce: ["Hello", " ", "world", "."]
        assert_eq!(words, vec!["Hello", " ", "world", "."]);
    }

    #[test]
    fn test_make_words_with_punctuation() {
        let words = make_words("Hello, world!");
        // "Hello" ", " "world" "!"
        assert!(words.contains(&"Hello".to_string()));
        assert!(words.contains(&"world".to_string()));
    }

    #[test]
    fn test_make_words_apostrophe() {
        let words = make_words("DON'T STOP");
        // DON'T should be a single token
        assert!(words.contains(&"DON'T".to_string()));
    }

    #[test]
    fn test_make_words_empty() {
        assert!(make_words("").is_empty());
        assert!(make_words("   ").is_empty());
    }

    #[test]
    fn test_capitalize() {
        assert_eq!(capitalize("hello world"), "Hello world");
        assert_eq!(capitalize("hello. world"), "Hello. World");
        assert_eq!(capitalize("hi! bye"), "Hi! Bye");
    }

    #[test]
    fn test_upper() {
        assert_eq!(upper("hello"), "HELLO");
    }

    #[test]
    fn test_make_words_swedish() {
        let words = make_words("Kungafamiljen tillhör ätten Bernadotte");
        assert!(words.contains(&"Kungafamiljen".to_string()));
        assert!(words.contains(&"tillhör".to_string()));
        assert!(words.contains(&"ätten".to_string()));
        assert!(words.contains(&"Bernadotte".to_string()));
    }

    #[test]
    fn test_capitalize_swedish() {
        assert_eq!(capitalize("kungafamiljen är stor"), "Kungafamiljen är stor");
        assert_eq!(capitalize("hej! ätten bernadotte"), "Hej! Ätten bernadotte");
    }

    #[test]
    fn test_upper_swedish() {
        assert_eq!(upper("ätten"), "ÄTTEN");
        assert_eq!(upper("kungafamiljen är"), "KUNGAFAMILJEN ÄR");
    }
}
