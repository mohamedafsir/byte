//! Serena's model, stored as small as possible (see tools/) and unpacked when the voice starts.

use rten::{Model, ModelOptions, OpRegistry, RunOptions, ThreadPool, op_types as op};
use rten_tensor::{Tensor, prelude::*};
use std::sync::Arc;

use crate::Res;

/// Numbers that describe the voice, for one text length.
const STYLE: usize = 256;

pub struct Serena {
    model: Model,
    styles: Vec<f32>,
    threads: Arc<ThreadPool>,
}

impl Serena {
    pub fn new() -> Res<Self> {
        // Only the parts this model uses, which keeps the program small.
        let ops = OpRegistry::with_ops(&[
            &op::Add, &op::And, &op::Atan, &op::Cast, &op::Clip, &op::Concat, &op::ConstantOfShape, &op::Conv, &op::ConvTranspose, &op::Cos,
            &op::CumSum, &op::Div, &op::Equal, &op::Exp, &op::Expand, &op::Floor, &op::Gather, &op::Gemm, &op::Greater, &op::LayerNormalization,
            &op::LeakyRelu, &op::Less, &op::LessOrEqual, &op::LSTM, &op::MatMul, &op::Min, &op::Mul, &op::Pad, &op::Pow, &op::RandomNormalLike,
            &op::Range, &op::Reciprocal, &op::ReduceMean, &op::ReduceSum, &op::Reshape, &op::Resize, &op::Round, &op::Shape, &op::Sigmoid, &op::Sin,
            &op::Slice, &op::Softmax, &op::Sqrt, &op::Sub, &op::Tanh, &op::Transpose, &op::Unsqueeze, &op::Where,
        ]);
        let numbers = weights(&unpack(include_bytes!("../model/weights.z"))?);
        let mut options = ModelOptions::with_ops(ops);
        // rten 0.28 joins some steps of this model wrongly and then can't run it.
        options.enable_optimization(false);
        options.external_data("w.data", numbers);
        let model = options.load(unpack(include_bytes!("../model/skeleton.z"))?)?;
        let styles = unpack(include_bytes!("../model/serena.z"))?.chunks_exact(2).map(half).collect();
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4);
        Ok(Self { model, styles, threads: Arc::new(ThreadPool::with_num_threads(cores)) })
    }

    /// Turns the numbers of sounds into a wave, and tells how long each sound lasts.
    pub fn run(&self, ids: Vec<i32>, speed: f32) -> Res<(Vec<f32>, Vec<i32>)> {
        let row = (ids.len() - 1).min(self.styles.len() / STYLE - 1);
        let style = self.styles[row * STYLE..(row + 1) * STYLE].to_vec();
        let inputs = vec![
            (self.model.node_id("input_ids")?, Tensor::from_data(&[1, ids.len()], ids).into()),
            (self.model.node_id("style")?, Tensor::from_data(&[1, STYLE], style).into()),
            (self.model.node_id("speed")?, Tensor::from_data(&[1], vec![speed]).into()),
        ];
        let options = RunOptions::default().with_thread_pool(Some(self.threads.clone()));
        let mut out = self.model.run(inputs, self.model.output_ids(), Some(options))?.into_iter();
        let wave: Tensor<f32> = out.next().ok_or("no sound")?.try_into()?;
        let lengths: Tensor<i32> = out.next().ok_or("no lengths")?.try_into()?;
        Ok((wave.to_vec(), lengths.to_vec()))
    }
}

fn unpack(data: &[u8]) -> Res<Vec<u8>> {
    miniz_oxide::inflate::decompress_to_vec_zlib(data).map_err(|e| format!("damaged data: {e}").into())
}

/// Every number of the model as plain f32 bytes. Most are stored in 4 bits, in blocks that share
/// one scale. See tools/pack.py for the layout.
fn weights(data: &[u8]) -> Vec<u8> {
    const ENTRY: usize = 17;
    let int = |at: usize| u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]) as usize;
    let (entries, total) = (int(0), int(4));
    let mut out = Vec::with_capacity(total * 4);
    let mut rest = &data[8 + entries * ENTRY..];
    let mut take = |n: usize| {
        let (now, later) = rest.split_at(n);
        rest = later;
        now
    };
    for e in 0..entries {
        let at = 8 + e * ENTRY;
        let (kind, inner, axis, block, count) = (data[at], int(at + 1), int(at + 5), int(at + 9), int(at + 13));
        if kind == 16 {
            out.extend(take(count * 2).chunks_exact(2).flat_map(|b| half(b).to_le_bytes()));
            continue;
        }
        let four_bits = kind & 63 == 4;
        let values = take(if four_bits { count.div_ceil(2) } else { count });
        // One scale for each place along the axis, or for each block of them.
        let blocks = if block == 0 { 0 } else { axis.div_ceil(block) };
        let scales = if block == 0 { axis } else { count / (inner * axis) * blocks * inner };
        let scales: Vec<f32> = if kind & 64 == 0 {
            take(scales * 2).chunks_exact(2).map(half).collect()
        } else {
            take(scales * 4).chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
        };
        for i in 0..count {
            let value = if four_bits {
                let pair = values[i / 2];
                // Move the 4 bits to the top and back, which keeps the sign.
                (if i % 2 == 0 { pair << 4 } else { pair & 0xF0 }) as i8 >> 4
            } else {
                values[i] as i8
            };
            let place = i / inner % axis;
            let scale = if block == 0 { place } else { (i / (inner * axis) * blocks + place / block) * inner + i % inner };
            out.extend((f32::from(value) * scales[scale]).to_le_bytes());
        }
    }
    out
}

/// A 16-bit float.
fn half(b: &[u8]) -> f32 {
    let v = u16::from_le_bytes([b[0], b[1]]);
    let (sign, exponent, fraction) = (if v >> 15 == 1 { -1.0 } else { 1.0 }, i32::from(v >> 10 & 31), f32::from(v & 1023) / 1024.0);
    sign * if exponent == 0 { fraction * 2f32.powi(-14) } else { (1.0 + fraction) * 2f32.powi(exponent - 15) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_16_bit_floats() {
        for (bits, value) in [(0x3C00u16, 1.0), (0xC000, -2.0), (0x3555, 0.333_251_95), (0x0001, 5.960_464_5e-8), (0, 0.0), (0x7BFF, 65504.0)] {
            assert_eq!(half(&bits.to_le_bytes()), value);
        }
    }

    #[test]
    fn unpacks_blocks() {
        // Two rows of three 4-bit numbers (1 -1 2 / -8 7 0). Blocks of two along the last axis.
        let mut d = Vec::new();
        for n in [1u32, 6] {
            d.extend(n.to_le_bytes());
        }
        d.push(4 | 64);
        for n in [1u32, 3, 2, 6] {
            d.extend(n.to_le_bytes());
        }
        d.extend([0xF1, 0x82, 0x07]);
        for s in [1f32, 10.0, 0.5, 100.0] {
            d.extend(s.to_le_bytes());
        }
        let got: Vec<f32> = weights(&d).chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        assert_eq!(got, [1.0, -1.0, 20.0, -4.0, 3.5, 0.0]);
    }
}
