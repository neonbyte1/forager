//! Messages on a stream: a `u32` length, then that many bytes.

use std::io::{Error, ErrorKind};

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub(crate) async fn write_frame(
    stream: &mut (impl AsyncWrite + Unpin),
    bytes: &[u8],
) -> Result<(), Error> {
    let length = u32::try_from(bytes.len()).map_err(|_| ErrorKind::InvalidInput)?;

    stream.write_all(&length.to_le_bytes()).await?;

    stream.write_all(bytes).await
}

/// Refuses a length above `limit` before making room for it.
pub(crate) async fn read_frame(
    stream: &mut (impl AsyncRead + Unpin),
    limit: usize,
) -> Result<Vec<u8>, Error> {
    let mut length = [0; size_of::<u32>()];

    stream.read_exact(&mut length).await?;

    let length = u32::from_le_bytes(length) as usize;

    if length > limit {
        return Err(Error::new(ErrorKind::InvalidData, "message too large"));
    }

    let mut bytes = vec![0; length];

    stream.read_exact(&mut bytes).await?;

    Ok(bytes)
}

#[cfg(test)]
mod tests;
