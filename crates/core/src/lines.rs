//! Splits an answer into lines while it is still arriving.

use futures_util::StreamExt;
use futures_util::stream::BoxStream;

use crate::Result;

pub struct Lines {
    body: BoxStream<'static, reqwest::Result<Vec<u8>>>,
    waiting: Vec<u8>,
}

impl Lines {
    pub fn new(response: reqwest::Response) -> Self {
        let body = response.bytes_stream().map(|part| part.map(|bytes| bytes.to_vec()));
        Self { body: body.boxed(), waiting: Vec::new() }
    }

    /// Safe to abandon halfway: what has arrived is kept for the next call. Lines can be
    /// empty, because servers send empty ones to show that they are still there.
    pub async fn next(&mut self) -> Result<Option<Vec<u8>>> {
        loop {
            if let Some(end) = self.waiting.iter().position(|byte| *byte == b'\n') {
                let mut line: Vec<u8> = self.waiting.drain(..=end).collect();
                line.pop();
                return Ok(Some(line));
            }
            match self.body.next().await {
                Some(part) => self.waiting.extend(part?),
                None if self.waiting.is_empty() => return Ok(None),
                None => return Ok(Some(std::mem::take(&mut self.waiting))),
            }
        }
    }
}
