use crate::brain::Model;

/// Swap table: when a word on the left is used as input, it becomes the word on
/// the right when used as a keyword. This mirrors pronoun/perspective swapping.
pub const SWAPS: &[(&str, &str)] = &[
    ("DISLIKE", "LIKE"),
    ("HATE", "LOVE"),
    ("I", "YOU"),
    ("I'D", "YOU'D"),
    ("I'LL", "YOU'LL"),
    ("I'M", "YOU'RE"),
    ("I'VE", "YOU'VE"),
    ("LIKE", "DISLIKE"),
    ("LOVE", "HATE"),
    ("ME", "YOU"),
    ("MINE", "YOURS"),
    ("MY", "YOUR"),
    ("MYSELF", "YOURSELF"),
    ("NO", "YES"),
    ("WHY", "BECAUSE"),
    ("YES", "NO"),
    ("YOU", "I"),
    ("YOU", "ME"),
    ("YOU'D", "I'D"),
    ("YOU'LL", "I'LL"),
    ("YOU'RE", "I'M"),
    ("YOU'VE", "I'VE"),
    ("YOUR", "MY"),
    ("YOURS", "MINE"),
    ("YOURSELF", "MYSELF"),
];

/// Words that cannot be used as keywords.
pub const BANNED: &[&str] = &[
    "A", "ABILITY", "ABLE", "ABOUT", "ABSOLUTE", "ABSOLUTELY", "ACROSS",
    "ACTUAL", "ACTUALLY", "AFTER", "AFTERNOON", "AGAIN", "AGAINST", "AGO",
    "AGREE", "ALL", "ALMOST", "ALONG", "ALREADY", "ALTHOUGH", "ALWAYS", "AM",
    "AN", "AND", "ANOTHER", "ANY", "ANYHOW", "ANYTHING", "ANYWAY", "ARE",
    "AREN'T", "AROUND", "AS", "AT", "AWAY", "BACK", "BAD", "BE", "BEEN",
    "BEFORE", "BEHIND", "BEING", "BELIEVE", "BELONG", "BEST", "BETTER",
    "BETWEEN", "BIG", "BIGGER", "BIGGEST", "BIT", "BOTH", "BUDDY", "BUT",
    "BY", "CALL", "CALLED", "CALLING", "CAME", "CAN", "CAN'T", "CANNOT",
    "CARE", "CARING", "CASE", "CATCH", "CAUGHT", "CERTAIN", "CERTAINLY",
    "CHANGE", "CLOSE", "CLOSER", "COME", "COMING", "COMMON", "CONSTANT",
    "CONSTANTLY", "COULD", "CURRENT", "DAY", "DAYS", "DERIVED", "DESCRIBE",
    "DESCRIBES", "DETERMINE", "DETERMINES", "DID", "DIDN'T", "DO", "DOES",
    "DOESN'T", "DOING", "DON'T", "DONE", "DOUBT", "DOWN", "EACH", "EARLIER",
    "EARLY", "ELSE", "ENJOY", "ESPECIALLY", "EVEN", "EVER", "EVERY",
    "EVERYBODY", "EVERYONE", "EVERYTHING", "FACT", "FAIR", "FAIRLY", "FAR",
    "FELLOW", "FEW", "FIND", "FINE", "FOR", "FORM", "FOUND", "FROM", "FULL",
    "FURTHER", "GAVE", "GET", "GETTING", "GIVE", "GIVEN", "GIVING", "GO",
    "GOING", "GONE", "GOOD", "GOT", "GOTTEN", "GREAT", "HAD", "HAS",
    "HASN'T", "HAVE", "HAVEN'T", "HAVING", "HELD", "HERE", "HIGH", "HOLD",
    "HOLDING", "HOW", "IF", "IN", "INDEED", "INSIDE", "INSTEAD", "INTO",
    "IS", "ISN'T", "IT", "IT'S", "ITS", "JUST", "KEEP", "KIND", "KNEW",
    "KNOW", "KNOWN", "LARGE", "LARGER", "LARGETS", "LAST", "LATE", "LATER",
    "LEAST", "LESS", "LET", "LET'S", "LEVEL", "LIKES", "LITTLE", "LONG",
    "LONGER", "LOOK", "LOOKED", "LOOKING", "LOOKS", "LOW", "MADE", "MAKE",
    "MAKING", "MANY", "MATE", "MAY", "MAYBE", "MEAN", "MEET", "MENTION",
    "MERE", "MIGHT", "MOMENT", "MORE", "MORNING", "MOST", "MOVE", "MUCH",
    "MUST", "NEAR", "NEARER", "NEVER", "NEXT", "NICE", "NOBODY", "NONE",
    "NOON", "NOONE", "NOT", "NOTE", "NOTHING", "NOW", "OBVIOUS", "OF", "OFF",
    "ON", "ONCE", "ONLY", "ONTO", "OPINION", "OR", "OTHER", "OUR", "OUT",
    "OVER", "OWN", "PART", "PARTICULAR", "PARTICULARLY", "PERHAPS", "PERSON",
    "PIECE", "PLACE", "PLEASANT", "PLEASE", "POPULAR", "PREFER", "PRETTY",
    "PUT", "QUITE", "REAL", "REALLY", "RECEIVE", "RECEIVED", "RECENT",
    "RECENTLY", "RELATED", "RESULT", "RESULTING", "RESULTS", "SAID", "SAME",
    "SAW", "SAY", "SAYING", "SEE", "SEEM", "SEEMED", "SEEMS", "SEEN",
    "SELDOM", "SENSE", "SET", "SEVERAL", "SHALL", "SHORT", "SHORTER",
    "SHOULD", "SHOW", "SHOWS", "SIMPLE", "SIMPLY", "SMALL", "SO", "SOME",
    "SOMEONE", "SOMETHING", "SOMETIME", "SOMETIMES", "SOMEWHERE", "SORT",
    "SORTS", "SPEND", "SPENT", "STILL", "STUFF", "SUCH", "SUGGEST",
    "SUGGESTION", "SUPPOSE", "SURE", "SURELY", "SURROUND", "SURROUNDS",
    "TAKE", "TAKEN", "TAKING", "TELL", "THAN", "THANK", "THANKS", "THAT",
    "THAT'S", "THATS", "THE", "THEIR", "THEM", "THEN", "THERE", "THEREFORE",
    "THESE", "THEY", "THING", "THINGS", "THIS", "THOSE", "THOUGH",
    "THOUGHTS", "THOUROUGHLY", "THROUGH", "TINY", "TO", "TODAY", "TOGETHER",
    "TOLD", "TOMORROW", "TOO", "TOTAL", "TOTALLY", "TOUCH", "TRY", "TWICE",
    "UNDER", "UNDERSTAND", "UNDERSTOOD", "UNTIL", "UP", "US", "USED",
    "USING", "USUALLY", "VARIOUS", "VERY", "WANT", "WANTED", "WANTS", "WAS",
    "WATCH", "WAY", "WAYS", "WE", "WE'RE", "WELL", "WENT", "WERE", "WHAT",
    "WHAT'S", "WHATEVER", "WHATS", "WHEN", "WHERE", "WHERE'S", "WHICH",
    "WHILE", "WHILST", "WHO", "WHO'S", "WHOM", "WILL", "WISH", "WITH",
    "WITHIN", "WONDER", "WONDERFUL", "WORSE", "WORST", "WOULD", "WRONG",
    "YESTERDAY", "YET",
];

/// Auxiliary keywords: can only supplement primary keywords.
pub const AUXILIARY: &[&str] = &[
    "DISLIKE", "HE", "HER", "HERS", "HIM", "HIS", "I", "I'D", "I'LL",
    "I'M", "I'VE", "LIKE", "ME", "MINE", "MY", "MYSELF", "ONE", "SHE",
    "THREE", "TWO", "YOU", "YOU'D", "YOU'LL", "YOU'RE", "YOU'VE", "YOUR",
    "YOURS", "YOURSELF",
];

/// Greeting words used when generating an initial greeting.
pub const GREETINGS: &[&str] = &[
    "G'DAY", "GREETINGS", "HELLO", "HI", "HOWDY", "WELCOME",
];

fn is_banned(word: &str) -> bool {
    BANNED.iter().any(|b| b.eq_ignore_ascii_case(word))
}

fn is_auxiliary(word: &str) -> bool {
    AUXILIARY.iter().any(|a| a.eq_ignore_ascii_case(word))
}

/// Apply swap substitution. Returns the swapped word or the original.
fn swap_word(word: &str) -> Vec<String> {
    let upper = word.to_uppercase();
    let mut results = Vec::new();
    for &(from, to) in SWAPS {
        if from == upper {
            results.push(to.to_string());
        }
    }
    if results.is_empty() {
        results.push(upper);
    }
    results
}

/// Add a keyword if it passes the filters (exists in model, starts with alnum, not banned, not aux).
fn add_key(model: &Model, keys: &mut Vec<u16>, word: &str) {
    let upper = word.to_uppercase();
    let symbol = model.dictionary.find_word(&upper);
    if symbol == 0 {
        return;
    }
    if !upper.chars().next().map(|c| c.is_alphanumeric()).unwrap_or(false) {
        return;
    }
    if is_banned(&upper) {
        return;
    }
    if is_auxiliary(&upper) {
        return;
    }
    if !keys.contains(&symbol) {
        keys.push(symbol);
    }
}

/// Add an auxiliary keyword (only if it IS in the aux list and exists in model).
fn add_aux(model: &Model, keys: &mut Vec<u16>, word: &str) {
    let upper = word.to_uppercase();
    let symbol = model.dictionary.find_word(&upper);
    if symbol == 0 {
        return;
    }
    if !upper.chars().next().map(|c| c.is_alphanumeric()).unwrap_or(false) {
        return;
    }
    if !is_auxiliary(&upper) {
        return;
    }
    if !keys.contains(&symbol) {
        keys.push(symbol);
    }
}

/// Extract keywords from input words, applying swap substitution.
/// First pass: add non-banned, non-aux keywords (with swap).
/// Second pass: add aux keywords only if primary keywords exist.
pub fn make_keywords(model: &Model, words: &[String]) -> Vec<u16> {
    let mut keys = Vec::new();

    // First pass: primary keywords (with swaps)
    for word in words {
        let swapped = swap_word(word);
        for sw in &swapped {
            add_key(model, &mut keys, sw);
        }
    }

    // Second pass: auxiliary keywords (only if we already have primary keywords)
    if !keys.is_empty() {
        for word in words {
            let swapped = swap_word(word);
            for sw in &swapped {
                add_aux(model, &mut keys, sw);
            }
        }
    }

    keys
}

/// Get the auxiliary word list as owned Strings (for use in babble).
pub fn aux_words() -> Vec<String> {
    AUXILIARY.iter().map(|s| s.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_swap_word() {
        let result = swap_word("I");
        assert_eq!(result, vec!["YOU"]);
    }

    #[test]
    fn test_swap_word_no_match() {
        let result = swap_word("COMPUTER");
        assert_eq!(result, vec!["COMPUTER"]);
    }

    #[test]
    fn test_is_banned() {
        assert!(is_banned("THE"));
        assert!(is_banned("the"));
        assert!(!is_banned("COMPUTER"));
    }

    #[test]
    fn test_is_auxiliary() {
        assert!(is_auxiliary("I"));
        assert!(is_auxiliary("YOU"));
        assert!(!is_auxiliary("COMPUTER"));
    }
}
