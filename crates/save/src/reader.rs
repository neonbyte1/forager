use crate::error::Error;

/// Ends every string in a save.
pub(crate) const NUL: u8 = 0;

pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    pub(crate) const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, position: 0 }
    }

    pub(crate) const fn position(&self) -> usize {
        self.position
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.position == self.bytes.len()
    }

    pub(crate) fn take(&mut self, len: usize) -> Result<&'a [u8], Error> {
        let taken = self.bytes[self.position..]
            .get(..len)
            .ok_or(Error::Truncated)?;

        self.position += len;

        Ok(taken)
    }

    pub(crate) fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let mut out = [0; N];

        out.copy_from_slice(self.take(N)?);

        Ok(out)
    }

    pub(crate) fn u8(&mut self) -> Result<u8, Error> {
        Ok(u8::from_le_bytes(self.array()?))
    }

    pub(crate) fn u16(&mut self) -> Result<u16, Error> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    pub(crate) fn u32(&mut self) -> Result<u32, Error> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    /// The bytes up to the next NUL, which is consumed too.
    pub(crate) fn c_string(&mut self) -> Result<&'a [u8], Error> {
        let len = self.bytes[self.position..]
            .iter()
            .position(|&byte| byte == NUL)
            .ok_or(Error::Truncated)?;
        let text = self.take(len)?;

        self.position += size_of_val(&NUL);

        Ok(text)
    }
}
