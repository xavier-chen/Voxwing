//! Streaming English Zipformer2. One greedy non-blank per encoder frame.
//! The prediction network runs only when the two-token history changes.
use anyhow::{Context, Result, ensure};
use ort::{session::Session, value::Tensor};
use std::path::Path;

const DIM: usize = 512;
const VOCAB: usize = 500;
pub(super) struct Transducer {
    prediction: Session,
    joiner: Session,
    tokens: Vec<String>,
    history: [i64; 2],
    projection: Vec<f32>,
    text: String,
}

impl Transducer {
    pub fn open(path: &Path, tokens: &str) -> Result<Self> {
        let mut vocab = vec![];
        for line in tokens.lines() {
            let (symbol, id) = line
                .rsplit_once(' ')
                .context("Invalid English vocabulary")?;
            ensure!(
                id.parse::<usize>()? == vocab.len(),
                "Non-contiguous token IDs"
            );
            vocab.push(symbol.replace('▁', " ").to_ascii_lowercase());
        }
        ensure!(
            vocab.len() == VOCAB + 2 && vocab[0] == "<blk>" && vocab[VOCAB] == "#0",
            "Expected the bundled 500-piece English vocabulary"
        );
        let mut model = Self {
            prediction: super::session(
                &path.join("decoder-epoch-99-avg-1-chunk-16-left-128.int8.onnx"),
            )?,
            joiner: super::session(
                &path.join("joiner-epoch-99-avg-1-chunk-16-left-128.int8.onnx"),
            )?,
            tokens: vocab,
            history: [0; 2],
            projection: Vec::new(),
            text: String::new(),
        };
        model.reset()?;
        Ok(model)
    }
    pub fn reset(&mut self) -> Result<()> {
        self.text.clear();
        self.history = [-1, 0];
        self.predict()
    }
    fn predict(&mut self) -> Result<()> {
        let h = Tensor::from_array(([1, 2], self.history.to_vec()))?;
        let out = self.prediction.run(ort::inputs![h])?;
        let (_, projection) = out[0].try_extract_tensor::<f32>()?;
        ensure!(projection.len() == DIM, "Unexpected prediction shape");
        self.projection.clear();
        self.projection.extend_from_slice(projection);
        Ok(())
    }
    pub fn accept(&mut self, frames: &[f32]) -> Result<()> {
        ensure!(frames.len().is_multiple_of(DIM), "Unexpected encoder shape");
        for frame in frames.as_chunks::<DIM>().0 {
            let id = {
                let enc = Tensor::from_array(([1, DIM], frame.to_vec()))?;
                let dec = Tensor::from_array(([1, DIM], self.projection.clone()))?;
                let out = self.joiner.run(ort::inputs![enc, dec])?;
                let (_, scores) = out[0].try_extract_tensor::<f32>()?;
                ensure!(scores.len() == VOCAB, "Unexpected joiner vocabulary");
                scores
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.total_cmp(b.1))
                    .unwrap()
                    .0
            };
            if id > 2 {
                self.text.push_str(&self.tokens[id]);
                self.history = [self.history[1], id as i64];
                self.predict()?;
            }
        }
        Ok(())
    }
    pub fn text(&self) -> &str {
        self.text.trim()
    }
}
