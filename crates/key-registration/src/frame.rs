//! One length-prefixed postcard message in each direction.

use std::io;

use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};

const MAX_MESSAGE: usize = 4096;

pub(crate) async fn read<T: DeserializeOwned>(
    stream: &mut (impl AsyncRead + Unpin),
) -> io::Result<T> {
    let length = usize::from(stream.read_u16_le().await?);
    if length > MAX_MESSAGE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "message exceeds 4 KiB"));
    }
    let mut message = vec![0; length];
    stream.read_exact(&mut message).await?;
    postcard::from_bytes(&message)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

pub(crate) async fn write<T: Serialize>(
    stream: &mut (impl AsyncWrite + Unpin),
    message: &T,
) -> io::Result<()> {
    // The prefix and the body go out in one write, so a peer never waits for
    // the second half of a frame.
    let mut frame = postcard::to_extend(message, vec![0; 2]).map_err(io::Error::other)?;
    let length = u16::try_from(frame.len() - 2).map_err(io::Error::other)?;
    frame[..2].copy_from_slice(&length.to_le_bytes());
    stream.write_all(&frame).await?;
    stream.flush().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn carries_a_message() {
        let mut wire = Vec::new();
        write(&mut wire, &"key").await.unwrap();
        assert_eq!(hex::encode(&wire), "0400036b6579");
        assert_eq!(
            read::<String>(&mut wire.as_slice())
                .await
                .unwrap(),
            "key"
        );
    }

    #[tokio::test]
    async fn refuses_a_message_above_the_limit_before_it_arrives() {
        let error = read::<String>(&mut [0x01, 0x10].as_slice())
            .await
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }
}
