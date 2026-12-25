use crate::lexicon::PhonemeEntry;
use std::collections::HashMap;

pub(crate) fn unpack(data: &[u8]) -> Vec<u8> {
    miniz_oxide::inflate::decompress_to_vec_zlib(data).expect("damaged data")
}

pub fn load_us_gold() -> HashMap<String, PhonemeEntry> {
    serde_json::from_slice(&unpack(include_bytes!("../data/us_gold.z"))).expect("damaged dictionary")
}

pub fn load_us_silver() -> HashMap<String, PhonemeEntry> {
    HashMap::new()
}
