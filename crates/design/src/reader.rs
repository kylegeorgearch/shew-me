/// Reads values from untrusted data, with the smallest part first unless the name
/// ends in `be`. Every method returns `None`
/// at the end of the data, so a damaged file can never cause a panic.
pub(crate) struct Reader<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    pub fn at(data: &'a [u8], position: usize) -> Self {
        Self { data, position }
    }

    pub fn bytes(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.position.checked_add(count)?;
        let bytes = self.data.get(self.position..end)?;
        self.position = end;
        Some(bytes)
    }

    pub fn skip(&mut self, count: usize) -> Option<()> {
        self.bytes(count).map(|_| ())
    }

    pub fn u8(&mut self) -> Option<u8> {
        self.bytes(1).map(|b| b[0])
    }

    pub fn u16(&mut self) -> Option<u16> {
        self.bytes(2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn i16(&mut self) -> Option<i16> {
        self.bytes(2).map(|b| i16::from_le_bytes([b[0], b[1]]))
    }

    pub fn u32(&mut self) -> Option<u32> {
        self.bytes(4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// Two bytes, for formats where each step takes two.
    pub fn pair(&mut self) -> Option<(u8, u8)> {
        self.bytes(2).map(|b| (b[0], b[1]))
    }

    pub fn u16_be(&mut self) -> Option<u16> {
        self.bytes(2).map(|b| u16::from_be_bytes([b[0], b[1]]))
    }

    pub fn i16_be(&mut self) -> Option<i16> {
        self.bytes(2).map(|b| i16::from_be_bytes([b[0], b[1]]))
    }

    pub fn u32_be(&mut self) -> Option<u32> {
        self.bytes(4)
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// The next `count` bytes, or as many as there are. Also returns whether
    /// they were all there.
    pub fn up_to(&mut self, count: usize) -> (&'a [u8], bool) {
        let rest = self.data.get(self.position..).unwrap_or_default();
        let bytes = &rest[..count.min(rest.len())];
        self.position += bytes.len();
        (bytes, bytes.len() == count)
    }

    /// Text with its length in the first byte. The inner value is `None` when
    /// the text is blank.
    pub fn text(&mut self) -> Option<Option<String>> {
        let length = self.u8()?;
        self.bytes(usize::from(length)).map(clean_text)
    }
}

/// Decodes text, falling back to Latin-1 for files that are not UTF-8.
pub(crate) fn clean_text(bytes: &[u8]) -> Option<String> {
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    };
    let text = text.trim_matches(|c: char| c.is_whitespace() || c.is_control());
    (!text.is_empty()).then(|| text.to_owned())
}
