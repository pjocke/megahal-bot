use rand::Rng;
use std::time::Instant;

// Sentinel symbols matching the C implementation
pub const ERROR_SYMBOL: u16 = 0; // <ERROR>
pub const FIN_SYMBOL: u16 = 1; // <FIN>

const TIMEOUT_SECS: u64 = 1;

/// A node in the n-gram trie. Children are kept sorted by symbol for binary search.
#[derive(Clone)]
pub struct TreeNode {
    pub symbol: u16,
    pub usage: u32,
    pub count: u16,
    pub children: Vec<usize>, // indices into Model::arena
}

impl TreeNode {
    pub fn new(symbol: u16) -> Self {
        Self {
            symbol,
            usage: 0,
            count: 0,
            children: Vec::new(),
        }
    }
}

/// Dictionary mapping words to symbol IDs and back.
/// `entries[symbol_id]` gives the word string.
/// `index` is sorted alphabetically; `index[i]` is a symbol ID.
pub struct Dictionary {
    pub entries: Vec<String>,
    index: Vec<usize>,
}

impl Dictionary {
    pub fn new() -> Self {
        let mut dict = Self {
            entries: Vec::new(),
            index: Vec::new(),
        };
        dict.add_word("<ERROR>"); // symbol 0
        dict.add_word("<FIN>"); // symbol 1
        dict
    }

    /// Add a word, returning its symbol ID. If already present, return existing ID.
    pub fn add_word(&mut self, word: &str) -> u16 {
        let (pos, found) = self.search(word);
        if found {
            return self.index[pos] as u16;
        }
        let id = self.entries.len();
        self.entries.push(word.to_string());
        self.index.insert(pos, id);
        id as u16
    }

    /// Find the symbol ID for a word, returning 0 (<ERROR>) if not found.
    pub fn find_word(&self, word: &str) -> u16 {
        let (pos, found) = self.search(word);
        if found {
            self.index[pos] as u16
        } else {
            0
        }
    }

    /// Binary search the sorted index. Returns (position, found).
    fn search(&self, word: &str) -> (usize, bool) {
        if self.index.is_empty() {
            return (0, false);
        }
        let mut min = 0usize;
        let mut max = self.index.len() - 1;
        loop {
            let middle = (min + max) / 2;
            let cmp = wordcmp(word, &self.entries[self.index[middle]]);
            if cmp == std::cmp::Ordering::Equal {
                return (middle, true);
            } else if cmp == std::cmp::Ordering::Greater {
                if max == middle {
                    return (middle + 1, false);
                }
                min = middle + 1;
            } else {
                if min == middle {
                    return (middle, false);
                }
                max = middle - 1;
            }
        }
    }
}

/// Case-insensitive word comparison (matching C's wordcmp).
fn wordcmp(a: &str, b: &str) -> std::cmp::Ordering {
    let a_upper = a.to_uppercase();
    let b_upper = b.to_uppercase();
    a_upper.cmp(&b_upper)
}

/// The MegaHAL language model.
pub struct Model {
    pub order: u8,
    pub forward: usize,  // root node index in arena
    pub backward: usize, // root node index in arena
    pub dictionary: Dictionary,
    arena: Vec<TreeNode>,
    context: Vec<Option<usize>>, // order+2 context node indices
    used_key: bool,
}

impl Model {
    pub fn new(order: u8) -> Self {
        let mut arena = Vec::new();
        let forward = Self::alloc_node(&mut arena, 0);
        let backward = Self::alloc_node(&mut arena, 0);
        let context = vec![None; (order as usize) + 2];
        Self {
            order,
            forward,
            backward,
            dictionary: Dictionary::new(),
            arena,
            context,
            used_key: false,
        }
    }

    fn alloc_node(arena: &mut Vec<TreeNode>, symbol: u16) -> usize {
        let idx = arena.len();
        arena.push(TreeNode::new(symbol));
        idx
    }

    /// Binary search for a symbol among a node's children.
    /// Returns (position, found).
    fn search_node(&self, node_idx: usize, symbol: u16) -> (usize, bool) {
        let node = &self.arena[node_idx];
        if node.children.is_empty() {
            return (0, false);
        }
        let mut min = 0usize;
        let mut max = node.children.len() - 1;
        loop {
            let middle = (min + max) / 2;
            let child_sym = self.arena[node.children[middle]].symbol;
            let cmp = (symbol as i32) - (child_sym as i32);
            if cmp == 0 {
                return (middle, true);
            } else if cmp > 0 {
                if max == middle {
                    return (middle + 1, false);
                }
                min = middle + 1;
            } else {
                if min == middle {
                    return (middle, false);
                }
                max = middle - 1;
            }
        }
    }

    /// Find a child node with the given symbol. Returns None if not found.
    fn find_symbol(&self, node_idx: usize, symbol: u16) -> Option<usize> {
        let (pos, found) = self.search_node(node_idx, symbol);
        if found {
            Some(self.arena[node_idx].children[pos])
        } else {
            None
        }
    }

    /// Find or create a child node with the given symbol. Returns child index.
    fn find_symbol_add(&mut self, node_idx: usize, symbol: u16) -> usize {
        let (pos, found) = self.search_node(node_idx, symbol);
        if found {
            self.arena[node_idx].children[pos]
        } else {
            let child_idx = Self::alloc_node(&mut self.arena, symbol);
            self.arena[node_idx].children.insert(pos, child_idx);
            child_idx
        }
    }

    /// Update statistics: find-or-create child, increment count (capped at 65535) and parent usage.
    fn add_symbol(&mut self, tree_idx: usize, symbol: u16) -> usize {
        let child_idx = self.find_symbol_add(tree_idx, symbol);
        if self.arena[child_idx].count < 65535 {
            self.arena[child_idx].count += 1;
            self.arena[tree_idx].usage += 1;
        }
        child_idx
    }

    /// Set context to default (all None).
    fn initialize_context(&mut self) {
        for c in self.context.iter_mut() {
            *c = None;
        }
    }

    /// Propagate a symbol through all context levels (update_model in C).
    fn update_model(&mut self, symbol: u16) {
        for i in (1..=(self.order as usize + 1)).rev() {
            if let Some(parent) = self.context[i - 1] {
                let child = self.add_symbol(parent, symbol);
                self.context[i] = Some(child);
            }
        }
    }

    /// Update context without adding statistics (update_context in C).
    fn update_context(&mut self, symbol: u16) {
        for i in (1..=(self.order as usize + 1)).rev() {
            if let Some(parent) = self.context[i - 1] {
                self.context[i] = self.find_symbol(parent, symbol);
            }
        }
    }

    /// Learn from a sequence of words.
    pub fn learn(&mut self, words: &[String]) {
        if words.len() <= self.order as usize {
            return;
        }

        // Forward pass
        self.initialize_context();
        self.context[0] = Some(self.forward);
        for word in words {
            let symbol = self.dictionary.add_word(word);
            self.update_model(symbol);
        }
        self.update_model(FIN_SYMBOL);

        // Backward pass
        self.initialize_context();
        self.context[0] = Some(self.backward);
        for word in words.iter().rev() {
            let symbol = self.dictionary.find_word(word);
            self.update_model(symbol);
        }
        self.update_model(FIN_SYMBOL);
    }

    /// Pick a seed symbol from keywords, preferring non-auxiliary keywords.
    fn seed(&self, keywords: &[u16], aux_words: &[String]) -> u16 {
        let mut rng = rand::rng();

        // Default: random symbol from forward root
        let root = &self.arena[self.forward];
        let default_symbol = if root.children.is_empty() {
            0
        } else {
            let idx = rng.random_range(0..root.children.len());
            self.arena[root.children[idx]].symbol
        };

        if keywords.is_empty() {
            return default_symbol;
        }

        // Try to find a non-auxiliary keyword
        let start = rng.random_range(0..keywords.len());
        for offset in 0..keywords.len() {
            let i = (start + offset) % keywords.len();
            let sym = keywords[i];
            if sym == 0 {
                continue;
            }
            let word = &self.dictionary.entries[sym as usize];
            let is_aux = aux_words
                .iter()
                .any(|a| a.eq_ignore_ascii_case(word));
            if !is_aux {
                return sym;
            }
        }

        default_symbol
    }

    /// Generate a symbol from the longest available context, favouring keywords.
    fn babble(
        &mut self,
        keywords: &[u16],
        aux_words: &[String],
        reply_words: &[u16],
    ) -> u16 {
        let mut rng = rand::rng();

        // Select longest available context
        let mut node_idx = None;
        for i in 0..=(self.order as usize) {
            if self.context[i].is_some() {
                node_idx = self.context[i];
            }
        }
        let node_idx = match node_idx {
            Some(idx) => idx,
            None => return 0,
        };

        let node = &self.arena[node_idx];
        if node.children.is_empty() {
            return 0;
        }

        let num_children = node.children.len();
        let usage = node.usage;
        let mut i = rng.random_range(0..num_children);
        let mut count = rng.random_range(0..usage) as i64;
        let mut symbol;

        loop {
            let child_idx = self.arena[node_idx].children[i];
            symbol = self.arena[child_idx].symbol;

            // Check if this symbol is a keyword we haven't used yet in the reply
            let is_keyword = keywords.contains(&symbol);
            let word = &self.dictionary.entries[symbol as usize];
            let is_aux = aux_words
                .iter()
                .any(|a| a.eq_ignore_ascii_case(word));
            let already_in_reply = reply_words
                .iter()
                .any(|&r| {
                    wordcmp(
                        &self.dictionary.entries[r as usize],
                        &self.dictionary.entries[symbol as usize],
                    ) == std::cmp::Ordering::Equal
                });

            if is_keyword && (self.used_key || !is_aux) && !already_in_reply {
                self.used_key = true;
                break;
            }

            count -= self.arena[child_idx].count as i64;
            if count < 0 {
                break;
            }
            i = if i >= num_children - 1 { 0 } else { i + 1 };
        }

        symbol
    }

    /// Generate a reply dictionary (sequence of symbol IDs) for the given keywords.
    fn reply_symbols(
        &mut self,
        keywords: &[u16],
        aux_words: &[String],
    ) -> Vec<u16> {
        let mut replies: Vec<u16> = Vec::new();

        // Forward generation
        self.initialize_context();
        self.context[0] = Some(self.forward);
        self.used_key = false;

        let mut start = true;
        loop {
            let symbol = if start {
                self.seed(keywords, aux_words)
            } else {
                self.babble(keywords, aux_words, &replies)
            };
            if symbol == ERROR_SYMBOL || symbol == FIN_SYMBOL {
                break;
            }
            start = false;
            replies.push(symbol);
            self.update_context(symbol);
        }

        // Backward generation
        self.initialize_context();
        self.context[0] = Some(self.backward);

        // Re-create context from existing reply
        if !replies.is_empty() {
            let end = replies.len().min(self.order as usize + 1);
            for i in (0..end).rev() {
                let sym = replies[i];
                self.update_context(sym);
            }
        }

        loop {
            let symbol = self.babble(keywords, aux_words, &replies);
            if symbol == ERROR_SYMBOL || symbol == FIN_SYMBOL {
                break;
            }
            replies.insert(0, symbol);
            self.update_context(symbol);
        }

        replies
    }

    /// Evaluate a reply's surprise value relative to the keywords.
    fn evaluate_reply(&mut self, keywords: &[u16], reply_syms: &[u16]) -> f64 {
        if reply_syms.is_empty() {
            return 0.0;
        }

        let mut entropy: f64 = 0.0;
        let mut num = 0;

        // Forward evaluation
        self.initialize_context();
        self.context[0] = Some(self.forward);
        for &sym in reply_syms {
            if keywords.contains(&sym) {
                let mut probability: f64 = 0.0;
                let mut count = 0;
                num += 1;
                for j in 0..self.order as usize {
                    if let Some(ctx_idx) = self.context[j] {
                        if let Some(child_idx) = self.find_symbol(ctx_idx, sym) {
                            let child_count = self.arena[child_idx].count as f64;
                            let ctx_usage = self.arena[ctx_idx].usage as f64;
                            probability += child_count / ctx_usage;
                            count += 1;
                        }
                    }
                }
                if count > 0 {
                    entropy -= (probability / count as f64).ln();
                }
            }
            self.update_context(sym);
        }

        // Backward evaluation
        self.initialize_context();
        self.context[0] = Some(self.backward);
        for &sym in reply_syms.iter().rev() {
            if keywords.contains(&sym) {
                let mut probability: f64 = 0.0;
                let mut count = 0;
                num += 1;
                for j in 0..self.order as usize {
                    if let Some(ctx_idx) = self.context[j] {
                        if let Some(child_idx) = self.find_symbol(ctx_idx, sym) {
                            let child_count = self.arena[child_idx].count as f64;
                            let ctx_usage = self.arena[ctx_idx].usage as f64;
                            probability += child_count / ctx_usage;
                            count += 1;
                        }
                    }
                }
                if count > 0 {
                    entropy -= (probability / count as f64).ln();
                }
            }
            self.update_context(sym);
        }

        if num >= 8 {
            entropy /= ((num - 1) as f64).sqrt();
        }
        if num >= 16 {
            entropy /= num as f64;
        }

        entropy
    }

    /// Check if two word sequences are dissimilar.
    fn dissimilar(input_syms: &[u16], reply_syms: &[u16]) -> bool {
        if input_syms.len() != reply_syms.len() {
            return true;
        }
        input_syms.iter().zip(reply_syms).any(|(a, b)| a != b)
    }

    /// Convert a sequence of symbol IDs back to a string.
    fn make_output(&self, syms: &[u16]) -> String {
        let mut out = String::new();
        for &sym in syms {
            if (sym as usize) < self.dictionary.entries.len() {
                out.push_str(&self.dictionary.entries[sym as usize]);
            }
        }
        out
    }

    /// Generate the best reply to the given input words.
    pub fn generate_reply(
        &mut self,
        input_words: &[String],
        keywords: &[u16],
        aux_words: &[String],
    ) -> String {
        // Convert input to symbols for dissimilarity check
        let input_syms: Vec<u16> = input_words
            .iter()
            .map(|w| self.dictionary.find_word(w))
            .collect();

        // Generate a default reply with no keywords
        let empty_kw: Vec<u16> = Vec::new();
        let default_reply = self.reply_symbols(&empty_kw, aux_words);
        let mut best_output = if Self::dissimilar(&input_syms, &default_reply) {
            self.make_output(&default_reply)
        } else {
            "I don't know enough to answer you yet!".to_string()
        };

        // Loop for TIMEOUT_SECS, generating and scoring replies
        let mut max_surprise: f64 = -1.0;
        let start = Instant::now();
        loop {
            let reply_syms = self.reply_symbols(keywords, aux_words);
            let surprise = self.evaluate_reply(keywords, &reply_syms);
            if surprise > max_surprise && Self::dissimilar(&input_syms, &reply_syms) {
                max_surprise = surprise;
                best_output = self.make_output(&reply_syms);
            }
            if start.elapsed().as_secs() >= TIMEOUT_SECS {
                break;
            }
        }

        best_output
    }

    // ---- Binary save/load matching C format ----

    pub fn save(&self, writer: &mut impl std::io::Write) -> std::io::Result<()> {
        writer.write_all(b"MegaHALv8")?;
        writer.write_all(&[self.order])?;
        self.save_tree(writer, self.forward)?;
        self.save_tree(writer, self.backward)?;
        self.save_dictionary(writer)?;
        Ok(())
    }

    fn save_tree(&self, writer: &mut impl std::io::Write, node_idx: usize) -> std::io::Result<()> {
        let node = &self.arena[node_idx];
        writer.write_all(&node.symbol.to_le_bytes())?;
        writer.write_all(&node.usage.to_le_bytes())?;
        writer.write_all(&node.count.to_le_bytes())?;
        writer.write_all(&(node.children.len() as u16).to_le_bytes())?;
        for &child in &node.children {
            self.save_tree(writer, child)?;
        }
        Ok(())
    }

    fn save_dictionary(&self, writer: &mut impl std::io::Write) -> std::io::Result<()> {
        let size = self.dictionary.entries.len() as u32;
        writer.write_all(&size.to_le_bytes())?;
        for entry in &self.dictionary.entries {
            let len = entry.len() as u8;
            writer.write_all(&[len])?;
            writer.write_all(entry.as_bytes())?;
        }
        Ok(())
    }

    pub fn load(reader: &mut impl std::io::Read) -> std::io::Result<Self> {
        let mut cookie = [0u8; 9];
        reader.read_exact(&mut cookie)?;
        if &cookie != b"MegaHALv8" {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Not a MegaHAL brain file",
            ));
        }

        let mut order_buf = [0u8; 1];
        reader.read_exact(&mut order_buf)?;
        let order = order_buf[0];

        let mut arena = Vec::new();
        let forward = Self::load_tree(reader, &mut arena)?;
        let backward = Self::load_tree(reader, &mut arena)?;
        let dictionary = Self::load_dictionary(reader)?;

        let context = vec![None; (order as usize) + 2];
        Ok(Self {
            order,
            forward,
            backward,
            dictionary,
            arena,
            context,
            used_key: false,
        })
    }

    fn load_tree(
        reader: &mut impl std::io::Read,
        arena: &mut Vec<TreeNode>,
    ) -> std::io::Result<usize> {
        let mut buf2 = [0u8; 2];
        let mut buf4 = [0u8; 4];

        reader.read_exact(&mut buf2)?;
        let symbol = u16::from_le_bytes(buf2);
        reader.read_exact(&mut buf4)?;
        let usage = u32::from_le_bytes(buf4);
        reader.read_exact(&mut buf2)?;
        let count = u16::from_le_bytes(buf2);
        reader.read_exact(&mut buf2)?;
        let branch = u16::from_le_bytes(buf2);

        let idx = arena.len();
        arena.push(TreeNode {
            symbol,
            usage,
            count,
            children: Vec::with_capacity(branch as usize),
        });

        for _ in 0..branch {
            let child_idx = Self::load_tree(reader, arena)?;
            arena[idx].children.push(child_idx);
        }

        Ok(idx)
    }

    fn load_dictionary(reader: &mut impl std::io::Read) -> std::io::Result<Dictionary> {
        let mut buf4 = [0u8; 4];
        reader.read_exact(&mut buf4)?;
        let size = u32::from_le_bytes(buf4) as usize;

        let mut dict = Dictionary {
            entries: Vec::new(),
            index: Vec::new(),
        };

        for _ in 0..size {
            let mut len_buf = [0u8; 1];
            reader.read_exact(&mut len_buf)?;
            let len = len_buf[0] as usize;
            let mut word_buf = vec![0u8; len];
            reader.read_exact(&mut word_buf)?;
            let word = String::from_utf8_lossy(&word_buf).to_string();
            dict.add_word(&word);
        }

        Ok(dict)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dictionary_add_and_find() {
        let mut dict = Dictionary::new();
        assert_eq!(dict.find_word("<ERROR>"), 0);
        assert_eq!(dict.find_word("<FIN>"), 1);

        let id = dict.add_word("HELLO");
        assert_eq!(id, 2);
        assert_eq!(dict.find_word("HELLO"), 2);

        // Adding again returns same ID
        assert_eq!(dict.add_word("HELLO"), 2);

        // Unknown word returns 0
        assert_eq!(dict.find_word("UNKNOWN"), 0);
    }

    #[test]
    fn test_model_learn_and_arena_growth() {
        let mut model = Model::new(5);
        let words: Vec<String> = "THE CAT SAT ON THE MAT ."
            .split_whitespace()
            .map(String::from)
            .collect();
        model.learn(&words);
        // Arena should have grown beyond the 2 root nodes
        assert!(model.arena.len() > 2);
        // Dictionary should contain the words
        assert_ne!(model.dictionary.find_word("CAT"), 0);
        assert_ne!(model.dictionary.find_word("MAT"), 0);
    }

    #[test]
    fn test_keyword_in_reply() {
        use crate::keywords;
        use crate::words;

        let mut model = Model::new(5);

        // Train on enough sentences to have overlapping vocabulary
        let sentences = [
            "UNDER 1700-TALET BLEV KAFFE EN POPULÄR DRYCK OCH ETT NJUTNINGSMEDEL BLAND BORGERSKAP OCH ADEL.",
            "ORDET FIKA I BETYDELSEN ATT DRICKA KAFFE FINNS BELAGT I SVENSKAN SEDAN 1910.",
            "FIKA ÄR EN SVENSK SAMHÄLLSINSTITUTION SOM INNEBÄR EN AVKOPPLANDE PAUS I KOMBINATION MED INTAGANDE AV KAFFE.",
            "FISKAR ÄR EN GRUPP VATTENLEVANDE RYGGRADSDJUR MED FENOR.",
            "DE FLESTA ARTER ANDAS MED GÄLAR OCH ÄR VÄXELVARMA.",
            "FISKARNA FINNS I STORT SETT ÖVERALLT DÄR DET FINNS MYCKET VATTEN.",
            "SVERIGE ÄR EN KONSTITUTIONELL MONARKI MED PARLAMENTARISK DEMOKRATI OCH UTVECKLAD EKONOMI.",
            "STOCKHOLM ÄR SVERIGES HUVUDSTAD OCH LANDETS STÖRSTA STAD MED MÅNGA INVÅNARE.",
            "DALAHÄSTEN ÄR EN AV DE VANLIGASTE SYMBOLERNA FÖR DALARNA MEN ÄVEN FÖR TRADITIONELL SVENSK ALLMOGEKULTUR.",
            "ETT VÄLUNDERSÖKT EXEMPEL PÅ ÖVERFISKNING ÄR STILLAHAVSSARDINEN UTANFÖR KALIFORNIEN.",
        ];
        for sentence in &sentences {
            let word_list = words::make_words(sentence);
            model.learn(&word_list);
        }

        // Verify KAFFE is in the dictionary
        let kaffe_sym = model.dictionary.find_word("KAFFE");
        assert_ne!(kaffe_sym, 0, "KAFFE should be in dictionary");

        // Generate reply with KAFFE as keyword
        let input = words::make_words("KAFFE");
        let aux = keywords::aux_words();
        let kw = keywords::make_keywords(&model, &input);
        assert!(!kw.is_empty(), "keywords should not be empty for KAFFE");
        assert!(kw.contains(&kaffe_sym), "KAFFE symbol should be in keywords");

        // Test reply_symbols directly — keyword must appear
        let reply_syms = model.reply_symbols(&kw, &aux);
        assert!(
            reply_syms.contains(&kaffe_sym),
            "reply_symbols must contain the seed keyword KAFFE, got symbols: {:?} = {}",
            reply_syms,
            model.make_output(&reply_syms)
        );

        // Test full generate_reply — keyword must appear in output
        let reply = model.generate_reply(&input, &kw, &aux);
        let reply_upper = reply.to_uppercase();
        assert!(
            reply_upper.contains("KAFFE"),
            "generate_reply must contain keyword KAFFE, got: {}",
            reply
        );
    }

    #[test]
    fn test_save_load_roundtrip() {
        let mut model = Model::new(5);
        let words: Vec<String> = "HELLO WORLD THIS IS A TEST SENTENCE FOR MEGAHAL ."
            .split_whitespace()
            .map(String::from)
            .collect();
        model.learn(&words);

        let mut buf = Vec::new();
        model.save(&mut buf).unwrap();

        let loaded = Model::load(&mut &buf[..]).unwrap();
        assert_eq!(loaded.order, 5);
        assert_eq!(loaded.dictionary.entries.len(), model.dictionary.entries.len());
        assert_ne!(loaded.dictionary.find_word("HELLO"), 0);
    }
}
