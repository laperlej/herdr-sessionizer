#[derive(Debug, Default)]
pub struct TextInput {
    text: Vec<char>,
}

impl TextInput {
    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    pub fn handle_backspace(&mut self) {
        self.text.pop();
    }

    pub fn handle_delete_word(&mut self) {
        let mut i = self.text.len();
        while i > 0 && self.text[i - 1].is_whitespace() {
            i -= 1;
        }
        while i > 0 && !self.text[i - 1].is_whitespace() {
            i -= 1;
        }
        self.text.truncate(i);
    }

    pub fn handle_char(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        self.text.push(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(s: &str) -> TextInput {
        let mut input = TextInput::default();
        s.chars().for_each(|c| input.handle_char(c));
        input
    }

    #[test]
    fn ignores_control_characters() {
        assert_eq!(typed("a\tb\nc").text(), "abc");
    }

    #[test]
    fn delete_word_removes_last_word_and_trailing_space() {
        let mut input = typed("foo bar  ");
        input.handle_delete_word();
        assert_eq!(input.text(), "foo ");
        input.handle_delete_word();
        assert_eq!(input.text(), "");
    }

    #[test]
    fn backspace_on_empty_is_noop() {
        let mut input = TextInput::default();
        input.handle_backspace();
        assert_eq!(input.text(), "");
    }
}
