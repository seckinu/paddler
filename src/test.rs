#[cfg(test)]
mod tests {
    use itertools::Itertools;
    use strum::IntoEnumIterator;

    use crate::dictionary::Dictionary;
    use crate::pattern::{PaddlerMatchResult, PatternMatches};
    use crate::segment::Segment;
    use std::collections::{HashMap, HashSet};
    use std::str::FromStr;

    use crate::pattern::Pattern;
    use crate::word::Word;

    #[test]
    fn test_parse_pattern() {
        let pattern_str = "[-voice]#";
        let pattern = Pattern::from_str(pattern_str).unwrap();

        let word: Word = Word::new("'bout", "ˈbaʊt");

        assert!(pattern.matches(word.surface, false).is_some());
    }

    fn get_all_dicts() -> impl Iterator<Item = (String, Dictionary<'static>)> {
        let dict_entries = std::fs::read_dir("../paddler-dicts/data/")
            .expect("failed to read dictionaries folder");

        dict_entries.map(|e| {
            let entry = e.unwrap();
            let path = entry.path();
            let name = entry.file_name().into_string().unwrap();
            (name, Dictionary::from_file(path).unwrap())
        })
    }

    #[test]
    fn parse_dictionary() {
        use crate::dictionary::Dictionary;
        use crate::segment::Segment;

        let dict_entries = std::fs::read_dir("../paddler-dicts/data/")
            .expect("failed to read dictionaries folder");

        let mut all_errors = HashMap::new();
        let mut no_matching_symbol = HashMap::new();

        let mut total = 0f64;
        let mut success = 0f64;

        for entry in dict_entries {
            let entry = entry.unwrap();
            let dict_path = entry.path();
            let dict_name = entry.file_name();
            let dict = Dictionary::from_file(dict_path.clone())
                .expect(&format!("failed to open {:?}", dict_path));

            all_errors.entry(dict_name.clone()).or_insert_with(Vec::new);

            for word in dict.0 {
                total += 1.0;
                let mut iter = word.surface.chars().peekable();
                let mut errors = Vec::new();

                while let Some(_) = iter.peek() {
                    let segment = Segment::parse(&mut iter);
                    match segment {
                        Ok(_) => {
                            continue;
                        }
                        Err(err) => {
                            match &err {
                                crate::segment::SegmentError::NoMatchingIPASymbol(symbol) => {
                                    if symbol.is_empty() {
                                        panic!(
                                            "dict: '{:?}', word: '{}, {}', symbol: '{}'",
                                            &dict_name, word.orthography, word.surface, symbol
                                        )
                                    }
                                    *no_matching_symbol.entry(symbol.clone()).or_insert(1) += 1;
                                }
                                crate::segment::SegmentError::SyntaxError => {
                                    panic!(
                                        "SyntaxError this should never happen: {}, {}",
                                        word.orthography, word.surface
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
                    all_errors
                        .entry(dict_name.clone())
                        .or_insert(Vec::new())
                        .push((word, errors));
                }
            }
        }

        // eprintln!("{:?}", all_errors);
        eprintln!(
            "total errors: {:?}, {}",
            all_errors
                .iter()
                .map(|(dict, errors)| { (dict, errors.len()) })
                .collect::<Vec<_>>(),
            all_errors
                .iter()
                .map(|(_, errors)| { errors.len() })
                .sum::<usize>(),
        );
        eprintln!(
            "{:?}",
            no_matching_symbol
                .iter()
                .sorted_by(|(_, a), (_, b)| b.cmp(a))
                .collect::<Vec<_>>()
        );
        eprintln!("success rate: {}", (success / total) * 100.0);
        // eprintln!("{:?}", all_errors.entry("de.txt".into()));

        assert!(all_errors.is_empty());
    }

    #[test]
    fn test_features() {
        use crate::feature::{Feature, FeatureSet, FeatureState};

        let mut feature_results: HashMap<(Feature, FeatureState), HashSet<String>> = HashMap::new();

        for (_name, dict) in get_all_dicts() {
            for feature in Feature::iter() {
                for state in FeatureState::iter() {
                    let mut fs = FeatureSet([FeatureState::Neutral; 24]);
                    match state {
                        FeatureState::Positive => fs.enable(feature),
                        FeatureState::Negative => fs.disable(feature),
                        FeatureState::Neutral => continue,
                    }

                    let pattern = Pattern {
                        segments: vec![(Segment::FeatureSet(fs), 1)],
                        anchored_start: false,
                        anchored_end: false,
                        min_len: 0,
                    };

                    let results = dict.find_matches_map(
                        pattern,
                        false,
                        |(_word, PaddlerMatchResult(segments, range))| {
                            segments[range]
                                .iter()
                                .map(|(segment, _)| segment.surface_form().unwrap())
                                .join("")
                        },
                    );

                    // let hs: HashSet<_> = results.into_iter().collect();

                    feature_results
                        .entry((feature, state))
                        .or_insert(HashSet::new())
                        .extend(results);

                    // eprintln!("{:?}", hs);
                }
            }
        }

        for (feature, results) in feature_results.iter() {
            eprintln!("{:?}:\n {:?}\n", feature, results);
        }
        // eprintln!("{:?}", feature_results);

        panic!();
    }
}
