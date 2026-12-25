// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt::{Display, Write};

// The most a line takes: what a package states in few bytes may be many written out.
const MOST: usize = 256 << 20;

/// JSON written in order: what is written after a name is its value. Past its bound nothing is written, and it says so.
pub struct Json {
    text: String,
    most: usize,
}

impl Default for Json {
    fn default() -> Self {
        Json { text: String::new(), most: MOST }
    }
}

impl Json {
    /// What was written, and nothing after it.
    pub fn take(&mut self) -> String {
        std::mem::take(&mut self.text)
    }

    /// Whether it is past its bound, and so not whole.
    pub fn is_full(&self) -> bool {
        self.text.len() > self.most
    }

    /// An object of what `fields` writes, each after its [`Json::name`].
    pub fn object(&mut self, fields: impl FnOnce(&mut Json)) {
        self.held('{', '}', fields);
    }

    /// An array of what `elements` writes.
    pub fn array(&mut self, elements: impl FnOnce(&mut Json)) {
        self.held('[', ']', elements);
    }

    fn held(&mut self, open: char, close: char, inner: impl FnOnce(&mut Json)) {
        if self.is_full() {
            return;
        }
        self.next();
        self.text.push(open);
        inner(self);
        self.text.push(close);
    }

    // What is written follows the start, a name or, after a comma, what was written before it.
    fn next(&mut self) {
        if !self.text.is_empty() && !self.text.ends_with(['{', '[', ':']) {
            self.text.push(',');
        }
    }

    /// The name of what is written next.
    pub fn name(&mut self, name: &str) -> &mut Json {
        self.text(name);
        self.text.push(':');
        self
    }

    /// `text`.
    pub fn text(&mut self, text: &str) {
        if self.is_full() {
            return;
        }
        self.next();
        self.text.push('"');
        for c in text.chars() {
            match c {
                '"' | '\\' => self.text.extend(['\\', c]),
                c if c < ' ' => _ = write!(self.text, "\\u{:04x}", c as u32),
                c => self.text.push(c),
            }
        }
        self.text.push('"');
    }

    /// An integer, or whether something holds.
    pub fn plain(&mut self, value: impl Display) {
        if self.is_full() {
            return;
        }
        self.next();
        _ = write!(self.text, "{value}");
    }

    /// `value`, as text where it is no number.
    pub fn number(&mut self, value: impl Display + Into<f64> + Copy) {
        match value.into().is_finite() {
            true => self.plain(value),
            false => self.text(&value.to_string()),
        }
    }

    /// Nothing.
    pub fn null(&mut self) {
        self.plain("null");
    }
}

#[cfg(test)]
mod tests {
    use super::Json;

    #[test]
    fn what_is_written_is_one_line_of_json_whatever_its_texts_hold() {
        let mut json = Json::default();
        json.object(|json| {
            json.name("a\"\n{").text("\\ü[");
            json.name("n").array(|json| {
                json.plain(-1);
                json.text("");
                json.null();
                json.array(|_| {});
                json.object(|_| {});
                json.number(0.5f32);
                json.number(f64::NAN);
            });
            json.name("last").plain(true);
        });
        assert_eq!(json.take(), r#"{"a\"\u000a{":"\\ü[","n":[-1,"",null,[],{},0.5,"NaN"],"last":true}"#);
    }

    #[test]
    fn nothing_is_written_past_the_bound_and_what_was_begun_anew_is_whole() {
        let mut json = Json { most: 20, ..Json::default() };
        json.array(|json| (0..1_000).for_each(|n| json.object(|json| json.name("a name").plain(n))));
        assert!(json.is_full() && json.take().len() < 40);
        json.plain(1);
        assert_eq!((json.is_full(), json.take()), (false, "1".to_string()));
    }
}
