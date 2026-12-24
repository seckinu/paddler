use std::{collections::HashMap, error::Error, path::PathBuf};

use crate::{
    pattern::{PaddlerMatchResult, Pattern, PatternMatches},
    segment::{Segment, SegmentError},
    word::Word,
};

#[cfg(feature = "rayon")]
use rayon::iter::{IntoParallelRefIterator, ParallelIterator};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Dictionary<'a>(pub Vec<Word<'a>>);

impl<'a> Dictionary<'a> {
    pub fn from_file(file_path: PathBuf) -> Result<Self, Box<dyn Error>> {
        let content: &'a str = Box::leak(Box::from(std::fs::read_to_string(file_path)?));
        let mut words = Vec::new();

        for line in content.lines() {
            let mut parts = line.split('\t');

            if let (Some(orthography), Some(surface)) = (parts.next(), parts.next()) {
                for surface in surface.split(',').map(|s| {
                    s.trim()
                        .trim_end_matches(['/', ']'])
                        .trim_start_matches(['/', '['])
                }) {
                    let word = Word::new(orthography, surface);
                    words.push(word);
                }
            }
        }

        Ok(Self(words))
    }

    pub fn verify(
        file_path: PathBuf,
    ) -> Result<
        (
            f64,
            f64,
            Vec<((String, String), Vec<SegmentError>)>,
            HashMap<SegmentError, u64>,
        ),
        Box<dyn std::error::Error>,
    > {
        let mut all_errors: Vec<((String, String), _)> = Vec::new();
        let mut no_matching_symbol = std::collections::HashMap::new();

        let mut error_types: HashMap<SegmentError, u64> = HashMap::new();

        let mut total = 0f64;
        let mut success = 0f64;

        let content: String = std::fs::read_to_string(&file_path)?;
        for line in content.lines() {
            let mut parts = line.split('\t');

            if let (Some(orthography), Some(surface)) = (parts.next(), parts.next()) {
                for surface in surface.split(',').map(|s| {
                    s.trim()
                        .trim_end_matches(['/', ']'])
                        .trim_start_matches(['/', '['])
                }) {
                    total += 1.0;
                    let mut iter = &mut surface.chars().peekable();
                    let mut errors = Vec::new();

                    while let Some(_) = iter.peek() {
                        let segment = Segment::parse(&mut iter);
                        match segment {
                            Ok(_) => {
                                continue;
                            }
                            Err(err) => {
                                *error_types.entry(err.clone()).or_insert(0) += 1;
                                match &err {
                                    crate::segment::SegmentError::NoMatchingIPASymbol(symbol) => {
                                        if symbol.is_empty() {
                                            panic!(
                                                "dict: '{:?}', word: '{}, {}', symbol: '{}'",
                                                &file_path, &orthography, &surface, symbol
                                            )
                                        }
                                        *no_matching_symbol.entry(symbol.clone()).or_insert(0) += 1;
                                    }
                                    crate::segment::SegmentError::SyntaxError => {
                                        panic!(
                                            "SyntaxError this should never happen: {}, {}",
                                            &orthography, &surface
                                        )
                                    }
                                }

                                errors.push(err);

                                continue;
                            }
                        }
                    }

                    if errors.is_empty() {
                        success += 1.0;
                    } else {
                        all_errors.push(((orthography.to_string(), surface.to_string()), errors));
                    }
                }
            }
        }

        return Ok((total, success, all_errors, error_types));
    }

    #[cfg(feature = "rayon")]
    pub fn find_matches_map<F, O>(&'a self, pattern: Pattern, strict: bool, map_op: F) -> Vec<O>
    where
        F: Fn((&'a Word, PaddlerMatchResult)) -> O + Sync + Send,
        O: Send,
    {
        self.0
            .par_iter()
            .filter_map(|word| pattern.matches(word.surface, strict).map(|m| (word, m)))
            .map(map_op)
            .collect()
    }

    #[cfg(not(feature = "rayon"))]
    pub fn find_matches_map<F, O>(&'a self, pattern: Pattern, strict: bool, map_op: F) -> Vec<O>
    where
        F: Fn((&'a Word, PaddlerMatchResult)) -> O,
    {
        self.0
            .iter()
            .filter_map(|word| pattern.matches(word.surface, strict).map(|m| (word, m)))
            .map(map_op)
            .collect()
    }

    #[cfg(feature = "rayon")]
    pub fn find_matches(
        &'a self,
        pattern: Pattern,
        strict: bool,
    ) -> Vec<(&'a Word<'a>, PaddlerMatchResult)> {
        self.0
            .par_iter()
            .filter_map(|word| pattern.matches(word.surface, strict).map(|m| (word, m)))
            .collect()
    }

    #[cfg(not(feature = "rayon"))]
    pub fn find_matches(
        &'a self,
        pattern: Pattern,
        strict: bool,
    ) -> Vec<(&'a Word<'a>, PaddlerMatchResult)> {
        self.0
            .iter()
            .filter_map(|word| pattern.matches(word.surface, strict).map(|m| (word, m)))
            .collect()
    }
}
