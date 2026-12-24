use std::{fmt::Display, iter::Peekable, str::FromStr};

use itertools::Itertools;
use thiserror::Error;

use crate::{
    IPA_INVENTORY,
    feature::FeatureSet,
    ipa::IPA,
    modifier::{Modifier, ModifierSet},
};

#[derive(Debug, PartialEq, Eq, Error, Hash, Clone)]
pub enum SegmentError {
    #[error("No matching IPA symbol found: {0}")]
    NoMatchingIPASymbol(String),

    #[error("Generix syntax error")]
    SyntaxError,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SegmentMatchResult {
    Match,
    NoMatch,
    SkipWord,
    SkipPattern,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Segment {
    IPA(IPA),
    FeatureSet(FeatureSet),
    Any,
    Stress(bool),
    SecondaryStress(bool),
    Syllable(bool),
    Set(Vec<(Segment, usize)>),
}

impl Segment {
    pub fn surface_form(&self) -> Option<String> {
        match self {
            Segment::IPA(ipa) => Some(ipa.to_string()),
            Segment::Stress(_) => Some("ˈ".to_string()),
            Segment::SecondaryStress(_) => Some("ˌ".to_string()),
            Segment::Syllable(_) => Some(".".to_string()),
            _ => None,
        }
    }
}

impl Display for Segment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Segment::IPA(ipa) => {
                f.write_str("IPA: { ")?;
                f.write_str(&ipa.to_string())?;

                // let features = ipa.features;
                // f.write_str(&format!(", Features: [ {features} ]"))?;

                f.write_str(" }")?;
            }
            Segment::FeatureSet(feature_set) => {
                f.write_str(&format!("FeatureSet: [ {feature_set} ]"))?;
            }
            Segment::Any => {
                f.write_str("Any")?;
            }
            Segment::Stress(_) => {
                f.write_str("Stress")?;
            }
            Segment::SecondaryStress(_) => {
                f.write_str("SecondaryStress")?;
            }
            Segment::Syllable(_) => {
                f.write_str("Syllable")?;
            }
            Segment::Set(segments) => {
                f.write_str("Set: { ")?;
                f.write_str(&segments.iter().map(|(s, _len)| s.to_string()).join(", "))?;
                f.write_str("}")?;
            }
        };

        Ok(())
    }
}

impl Segment {
    // self is from the pattern, other is from the word / dictionary
    pub fn matches(&self, other: &Segment) -> SegmentMatchResult {
        match (self, other) {
            (Segment::Any, _) => SegmentMatchResult::Match,
            (Segment::IPA(ipa1), Segment::IPA(ipa2)) => {
                if ipa1 == ipa2 {
                    SegmentMatchResult::Match
                } else {
                    SegmentMatchResult::NoMatch
                }
            }
            (Segment::FeatureSet(fs1), Segment::FeatureSet(fs2)) => {
                if fs2.matches(fs1) {
                    SegmentMatchResult::Match
                } else {
                    SegmentMatchResult::NoMatch
                }
            }
            (Segment::FeatureSet(fs), Segment::IPA(ipa)) => {
                if ipa.features.matches(fs) {
                    SegmentMatchResult::Match
                } else {
                    SegmentMatchResult::NoMatch
                }
            }
            (Segment::Stress(absent), Segment::Stress(_)) => {
                if *absent {
                    SegmentMatchResult::NoMatch
                } else {
                    SegmentMatchResult::Match
                }
            }
            (Segment::SecondaryStress(absent), Segment::SecondaryStress(_)) => {
                if *absent {
                    SegmentMatchResult::NoMatch
                } else {
                    SegmentMatchResult::Match
                }
            }

            (Segment::Syllable(absent), Segment::Syllable(_)) => {
                if *absent {
                    SegmentMatchResult::NoMatch
                } else {
                    SegmentMatchResult::Match
                }
            }
            (Segment::Syllable(absent), Segment::Stress(_) | Segment::SecondaryStress(_)) => {
                if *absent {
                    SegmentMatchResult::NoMatch
                } else {
                    SegmentMatchResult::Match
                }
            }

            (Segment::Set(segments), s2) if !s2.is_skippable() => {
                let mut results = segments.iter().map(|(s, _len)| s.matches(s2));

                if results.any(|result| result == SegmentMatchResult::Match) {
                    SegmentMatchResult::Match
                } else if results.any(|result| result == SegmentMatchResult::SkipWord) {
                    SegmentMatchResult::SkipPattern
                } else {
                    SegmentMatchResult::NoMatch
                }
            }

            (
                Segment::Syllable(true) | Segment::Stress(true) | Segment::SecondaryStress(true),
                _,
            ) => SegmentMatchResult::SkipPattern,

            _ => {
                if other.is_skippable() {
                    SegmentMatchResult::SkipWord
                } else {
                    SegmentMatchResult::NoMatch
                }
            }
        }
    }

    pub fn is_skippable(&self) -> bool {
        matches!(
            self,
            Segment::Stress(_) | Segment::Syllable(_) | Segment::SecondaryStress(_)
        )
    }

    const fn is_delimiter(c: char) -> bool {
        matches!(c, 'ˈ' | '\'' | '.' | 'ˌ' | '_' | '~' | '[' | '{')
    }

    pub fn parse(
        iter: &mut Peekable<impl Iterator<Item = char>>,
    ) -> Result<Option<(Self, usize)>, SegmentError> {
        let Some(peek) = iter.peek() else {
            return Ok(None);
        };

        if matches!(peek, 'ˈ' | '\'') {
            iter.next();
            Ok(Some((Segment::Stress(false), 1)))
        } else if matches!(peek, '.') {
            iter.next();
            Ok(Some((Segment::Syllable(false), 1)))
        } else if matches!(peek, '_') {
            iter.next();
            Ok(Some((Segment::Any, 1)))
        } else if matches!(peek, 'ˌ') {
            iter.next();
            Ok(Some((Segment::SecondaryStress(false), 1)))
        } else if matches!(peek, '~') {
            iter.next();

            let Some(inner_peek) = iter.next() else {
                return Err(SegmentError::SyntaxError);
            };

            return if matches!(inner_peek, 'ˈ' | '\'') {
                Ok(Some((Segment::Stress(true), 1)))
            } else if matches!(inner_peek, '.') {
                Ok(Some((Segment::Syllable(true), 1)))
            } else if matches!(inner_peek, 'ˌ') {
                Ok(Some((Segment::SecondaryStress(true), 1)))
            } else {
                Err(SegmentError::SyntaxError)
            };
        } else if matches!(peek, '[') {
            iter.next();

            let mut features_str = String::new();

            while let Some(c) = iter.peek() {
                if *c == ']' {
                    iter.next();
                    break;
                }

                features_str.push(*c);
                iter.next();
            }

            let features = FeatureSet::from_str(&features_str)
                .map_err(|_| SegmentError::NoMatchingIPASymbol(features_str.clone()))?;

            Ok(Some((
                Segment::FeatureSet(features),
                features_str.chars().count() + 1,
            )))
        } else if matches!(peek, '{') {
            iter.next();

            let mut source = String::new();

            loop {
                match iter.next() {
                    Some('}') => break,
                    Some('{') => return Err(SegmentError::SyntaxError),
                    Some(c) => source.push(c),
                    None => return Err(SegmentError::SyntaxError),
                }
            }

            let segments = source
                .split(",")
                .map(|s| {
                    if let Ok(inner) = Self::parse_all(s) {
                        if inner.len() != 1 {
                            return Err(SegmentError::SyntaxError);
                        }

                        Ok(inner[0].clone())
                    } else {
                        return Err(SegmentError::SyntaxError);
                    }
                })
                .collect::<Result<Vec<_>, _>>()?;

            Ok(Some((Segment::Set(segments), source.chars().count() + 1)))
        } else {
            let mut modifiers: ModifierSet = Default::default();
            let mut possible_ipa_symbol = String::with_capacity(4);
            let mut matches: &[usize];

            let mut base_ipa: Option<&IPA> = None;

            while let Some(c) = iter.peek() {
                if Self::is_delimiter(*c) {
                    base_ipa = IPA_INVENTORY.find_exact_match(&possible_ipa_symbol);
                    break;
                }

                if *c == '\u{361}' {
                    possible_ipa_symbol.push(*c);
                    iter.next();
                    continue;
                }

                if base_ipa.is_none() {
                    possible_ipa_symbol.push(*c);
                    matches = IPA_INVENTORY.find_possible_matches(&possible_ipa_symbol);

                    match matches.len() {
                        // no matches
                        0 => {
                            // beginning of symbol, no matches -> 0 from start
                            // continuation of a symbol, more than 1 matches to 0

                            if possible_ipa_symbol.chars().count() == 1 {
                                // might also be a pre-modifier
                                if let Some(modifier) = Modifier::from_char(*c)
                                    && modifier.is_pre()
                                {
                                    iter.next();
                                    possible_ipa_symbol.pop();

                                    modifiers.enable(modifier);

                                    continue;
                                }

                                iter.next();
                                while let Some(ch) = iter.peek()
                                    && let Some(_modifier) = Modifier::from_char(*ch)
                                {
                                    iter.next();
                                }
                                return Err(SegmentError::NoMatchingIPASymbol(possible_ipa_symbol));
                            } else {
                                possible_ipa_symbol.pop();

                                let Some(exact_match) =
                                    IPA_INVENTORY.find_exact_match(&possible_ipa_symbol)
                                else {
                                    return Err(SegmentError::NoMatchingIPASymbol(
                                        possible_ipa_symbol,
                                    ));
                                };

                                base_ipa = Some(exact_match);
                            }

                            continue;
                        }
                        1 => {
                            iter.next();
                            // either matches perfectly, or the only symbol that begins the same
                            let ipa = &IPA_INVENTORY[matches[0]];
                            if ipa.symbol == possible_ipa_symbol {
                                base_ipa = Some(ipa);
                            } else {
                                while let Some(inner_c) = iter.peek() {
                                    possible_ipa_symbol.push(*inner_c);

                                    if ipa.symbol == possible_ipa_symbol {
                                        iter.next();
                                        base_ipa = Some(&ipa);
                                        break;
                                    } else if ipa.symbol.starts_with(&possible_ipa_symbol) {
                                        iter.next();
                                        continue;
                                    } else {
                                        iter.next();
                                        while let Some(ch) = iter.peek()
                                            && let Some(_modifier) = Modifier::from_char(*ch)
                                        {
                                            iter.next();
                                        }

                                        return Err(SegmentError::NoMatchingIPASymbol(
                                            possible_ipa_symbol,
                                        ));
                                    }
                                }
                            }

                            continue;
                        }
                        // 2 or more possible matches
                        _ => {
                            iter.next();

                            if iter.peek().is_none() {
                                base_ipa = IPA_INVENTORY.find_exact_match(&possible_ipa_symbol);
                            }

                            continue;
                        }
                    };
                }

                // a modifier
                // can only be a post-modifier, since we cannot get here without finding an ipa symbol
                if let Some(modifier) = Modifier::from_char(*c) {
                    modifiers.enable(modifier);

                    iter.next();
                } else {
                    break;
                }
            }

            let ipa: IPA = IPA::with_modifiers(
                base_ipa.ok_or_else(|| {
                    SegmentError::NoMatchingIPASymbol(possible_ipa_symbol.clone())
                })?,
                modifiers,
            );

            Ok(Some((
                Segment::IPA(ipa),
                possible_ipa_symbol.chars().count() + modifiers.iter().filter(|b| **b).count(),
            )))
        }
    }

    pub fn parse_all(input: &str) -> Result<Vec<(Segment, usize)>, SegmentError> {
        let mut iter = input.chars().peekable();
        let mut segments: Vec<(Segment, usize)> = Default::default();
        while let Some(_) = iter.peek() {
            let segment = Segment::parse(&mut iter)?;
            match segment {
                Some(segment) => segments.push(segment),
                None => break,
            }
        }

        Ok(segments)
    }
}
