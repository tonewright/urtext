// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

// An object as its engine stores it, written field by field.
#[derive(Default)]
pub(crate) struct Out(pub(crate) Vec<u8>);

impl Out {
    pub(crate) fn put(&mut self, bytes: impl AsRef<[u8]>) -> &mut Out {
        self.0.extend(bytes.as_ref());
        self
    }

    pub(crate) fn word(&mut self, word: u32) -> &mut Out {
        self.put(word.to_le_bytes())
    }

    pub(crate) fn floats(&mut self, floats: &[f32]) -> &mut Out {
        floats.iter().for_each(|float| _ = self.put(float.to_le_bytes()));
        self
    }

    // An array of bytes, or a string.
    pub(crate) fn bytes(&mut self, bytes: impl AsRef<[u8]>) -> &mut Out {
        self.word(bytes.as_ref().len() as u32).put(bytes);
        self.0.resize(self.0.len().next_multiple_of(4), 0);
        self
    }

    pub(crate) fn array<T>(&mut self, all: &[T], put: impl Fn(&mut Out, &T)) -> &mut Out {
        self.word(all.len() as u32);
        all.iter().for_each(|one| put(self, one));
        self
    }

    // A reference to an object of the same file, or to none if `id` is 0.
    pub(crate) fn reference(&mut self, id: i64) -> &mut Out {
        self.word(0).put(id.to_le_bytes())
    }
}
