use std::{ops::Range, str::FromStr};

use thiserror::Error;

use crate::segment::{Segment, SegmentError, SegmentMatchResult};

#[derive(Debug, Error)]
pub enum PatternError {
    #[error(transparent)]
    SegmentError(#[from] SegmentError),

    #[error("Invalid pattern format")]
    InvalidPatternFormat,
}

#[derive(Debug, Clone)]
pub struct Pattern {
    pub segments: Vec<(Segment, usize)>,
    pub anchored_start: bool,
    pub anchored_end: bool,
    pub min_len: usize,
}

impl Pattern {
    pub fn new(pattern_str: &str) -> Result<Self, PatternError> {
        let anchored_start = pattern_str.starts_with('#');
        let anchored_end = pattern_str.ends_with('#');

        // this potentially panics on "#"
        let segments = Segment::parse_all(
            &pattern_str[anchored_start as usize..pattern_str.len() - anchored_end as usize],
        )?;

        let min_len = segments
            .iter()
            .filter(|(seg, _)| {
                !matches!(
                    seg,
                    Segment::Stress(true)
                        | Segment::SecondaryStress(true)
                        | Segment::Syllable(true)
                )
            })
            .count();

        Ok(Self {
            segments,
            anchored_start,
            anchored_end,
            min_len,
        })
    }
}

impl FromStr for Pattern {
    type Err = PatternError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

pub struct PaddlerMatchResult(pub Vec<(Segment, usize)>, pub Range<usize>);

pub trait PatternMatches<T> {
    fn matches(&self, word: T, strict: bool) -> Option<PaddlerMatchResult>;
}

impl PatternMatches<&[(Segment, usize)]> for Pattern {
    fn matches(&self, word: &[(Segment, usize)], strict: bool) -> Option<PaddlerMatchResult> {
        if word.len() < self.min_len {
            return None;
        }

        let mut start_word_idx = 0;

        let mut word_idx = 0;
        let mut pattern_idx = 0;

        loop {
            let word_segment = word.get(word_idx);
            let pattern_segment = self.segments.get(pattern_idx);

            match (word_segment, pattern_segment, strict) {
                (None, None, _) => {
                    return Some(PaddlerMatchResult(word.to_vec(), start_word_idx..word_idx));
                }
                (None, Some(_), _) => return None,
                (Some(_), None, _) => {
                    if self.anchored_end {
                        if self.anchored_start {
                            return None;
                        }

                        start_word_idx += 1;
                        word_idx = start_word_idx;
                        pattern_idx = 0;
                    } else {
                        return Some(PaddlerMatchResult(word.to_vec(), start_word_idx..word_idx));
                    }
                }
                (Some((ws, _wslen)), Some((ps, _pslen)), false) => match ps.matches(ws) {
                    SegmentMatchResult::Match => {
                        word_idx += 1;
                        pattern_idx += 1;
                    }
                    SegmentMatchResult::SkipWord => {
                        // if the first segment is skipped, do not include it
                        // in the match unless the pattern is anchored start
                        if word_idx == start_word_idx && !self.anchored_start {
                            start_word_idx += 1;
                            word_idx = start_word_idx;
                            pattern_idx = 0;
                        } else {
                            word_idx += 1
                        }
                    }
                    SegmentMatchResult::SkipPattern => pattern_idx += 1,

                    SegmentMatchResult::NoMatch => {
                        if self.anchored_start {
                            return None;
                        }

                        start_word_idx += 1;
                        word_idx = start_word_idx;
                        pattern_idx = 0;
                    }
                },
                (Some((ws, _wslen)), Some((ps, _pslen)), true) => match ps.matches(ws) {
                    SegmentMatchResult::Match => {
                        word_idx += 1;
                        pattern_idx += 1;
                    }

                    _ => {
                        if self.anchored_start {
                            return None;
                        }

                        start_word_idx += 1;
                        word_idx = start_word_idx;
                        pattern_idx = 0;
                    }
                },
            }
        }
    }
}

impl PatternMatches<&str> for Pattern {
    fn matches(&self, word: &str, strict: bool) -> Option<PaddlerMatchResult> {
        let mut word_iter = word.chars().peekable();

        // Patterns that are anchored end must match till the end,
        // thus parse all segments at once
        let mut word_segments: Vec<(Segment, usize)> = match self.anchored_end {
            true => Segment::parse_all(word).ok()?,
            false => {
                if let Ok(Some(ws)) = Segment::parse(&mut word_iter) {
                    vec![ws]
                } else {
                    return None;
                }
            }
        };

        let mut start_word_idx = 0;

        let mut word_idx = 0;
        let mut pattern_idx = 0;

        loop {
            if word_segments.get(word_idx).is_none() && !self.anchored_end {
                let ws: Result<Option<_>, SegmentError> = Segment::parse(&mut word_iter);

                if let Ok(Some(ws)) = ws {
                    word_segments.push(ws);
                } else if ws.is_err() {
                    return None;
                }
            }

            let word_segment = word_segments.get(word_idx);
            let pattern_segment = self.segments.get(pattern_idx);

            match (word_segment, pattern_segment, strict) {
                (None, None, _) => {
                    if !self.anchored_end {
                        while let Ok(Some(seg)) = Segment::parse(&mut word_iter) {
                            word_segments.push(seg);
                        }
                    }
                    return Some(PaddlerMatchResult(word_segments, start_word_idx..word_idx));
                }
                (None, Some(_), _) => return None,
                (Some(_), None, _) => {
                    if self.anchored_end {
                        if self.anchored_start {
                            return None;
                        }

                        start_word_idx += 1;
                        word_idx = start_word_idx;
                        pattern_idx = 0;
                    } else {
                        if !self.anchored_end {
                            while let Ok(Some(seg)) = Segment::parse(&mut word_iter) {
                                word_segments.push(seg);
                            }
                        }
                        return Some(PaddlerMatchResult(word_segments, start_word_idx..word_idx));
                    }
                }
                (Some((ws, _wslen)), Some((ps, _pslen)), false) => match ps.matches(ws) {
                    SegmentMatchResult::Match => {
                        word_idx += 1;
                        pattern_idx += 1;
                    }
                    SegmentMatchResult::SkipWord => {
                        // if the first segment is skipped, do not include it
                        // in the match unless the pattern is anchored start
                        if word_idx == start_word_idx && !self.anchored_start {
                            start_word_idx += 1;
                            word_idx = start_word_idx;
                            pattern_idx = 0;
                        } else {
                            word_idx += 1
                        }
                    }
                    SegmentMatchResult::SkipPattern => pattern_idx += 1,

                    SegmentMatchResult::NoMatch => {
                        if self.anchored_start {
                            return None;
                        }

                        start_word_idx += 1;
                        word_idx = start_word_idx;
                        pattern_idx = 0;
                    }
                },
                (Some((ws, _wslen)), Some((ps, _pslen)), true) => match ps.matches(ws) {
                    SegmentMatchResult::Match => {
                        word_idx += 1;
                        pattern_idx += 1;
                    }

                    _ => {
                        if self.anchored_start {
                            return None;
                        }

                        start_word_idx += 1;
                        word_idx = start_word_idx;
                        pattern_idx = 0;
                    }
                },
            }
        }
    }
}
