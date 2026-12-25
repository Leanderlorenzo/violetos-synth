//! The name field of the Save sheet: its text, caret and selection.
use violet::keyboard::{Key, Keyboard};

/// As the page's `maxlength`.
const LONGEST: usize = 32;

pub struct Field {
    pub text: String,
    /// In bytes, on a character's edge.
    pub caret: usize,
    /// All of it is marked, as the page marks it at first: what is typed takes its place.
    pub marked: bool,
}

impl Field {
    pub fn new(text: &str) -> Field {
        Field { text: text.into(), caret: text.len(), marked: !text.is_empty() }
    }

    /// Applies a key of the keyboard before the caret. False when nothing changed.
    pub fn press(&mut self, keyboard: &mut Keyboard, key: Key) -> bool {
        if self.marked {
            match key {
                Key::Shift | Key::Page(_) | Key::Go => {}
                Key::Back | Key::BackWord => {
                    self.clear();
                    return true;
                }
                _ => self.clear(),
            }
        }
        let full = self.text.chars().count() >= LONGEST;
        let before = self.text.clone();
        let after = self.text.split_off(self.caret);
        keyboard.press(key, &mut self.text, if full { 0 } else { usize::MAX });
        self.caret = self.text.len();
        self.text.push_str(&after);
        self.text != before
    }

    fn clear(&mut self) {
        self.text.clear();
        self.caret = 0;
        self.marked = false;
    }

    /// Puts the caret where a tap at `x` from the text's start says, by the widths `width` gives.
    pub fn point(&mut self, x: f32, mut width: impl FnMut(&str) -> f32) {
        self.marked = false;
        let mut nearest = (f32::MAX, 0);
        for edge in self.text.char_indices().map(|(i, _)| i).chain([self.text.len()]) {
            let away = (width(&self.text[..edge]) - x).abs();
            if away < nearest.0 {
                nearest = (away, edge);
            }
        }
        self.caret = nearest.1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(field: &mut Field, text: &str) {
        let mut keyboard = Keyboard::default();
        for ch in text.chars() {
            field.press(&mut keyboard, Key::Typed(ch));
        }
    }

    #[test]
    fn what_is_typed_takes_the_place_of_the_suggested_name() {
        let mut field = Field::new("Track 01");
        assert!(field.marked);
        typed(&mut field, "Pier");
        assert_eq!((field.text.as_str(), field.caret, field.marked), ("Pier", 4, false));
        let mut field = Field::new("Track 01");
        assert!(field.press(&mut Keyboard::default(), Key::Back));
        assert_eq!(field.text, "");
        assert!(!field.press(&mut Keyboard::default(), Key::Back));
    }

    #[test]
    fn a_name_has_thirty_two_characters_and_is_edited_at_the_caret() {
        let mut field = Field::new("");
        typed(&mut field, &"é".repeat(40));
        assert_eq!(field.text.chars().count(), 32);
        field.point(3.2, |text| text.chars().count() as f32);
        assert_eq!(field.caret, 6);
        assert!(field.press(&mut Keyboard::default(), Key::Back));
        typed(&mut field, "ab");
        assert_eq!(field.text, format!("ééa{}", "é".repeat(29)));
        assert_eq!(field.caret, 5);
    }
}
