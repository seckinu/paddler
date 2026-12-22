use clap::Parser;
use paddler::{
    dictionary::Dictionary,
    pattern::{PaddlerMatchResult, Pattern},
};
use std::{
    fs::File,
    io::{BufWriter, Write},
    path::PathBuf,
};

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    pattern: Pattern,

    #[arg(short, long, default_value = "en_US.txt")]
    dict: PathBuf,

    #[arg(short, long)]
    segmentize: bool,

    #[arg(long)]
    strict: bool,

    #[arg(short, long)]
    out: Option<PathBuf>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Args = Args::parse();

    if args.segmentize {
        let segments = args
            .pattern
            .segments
            .iter()
            .map(|(segment, _len)| format!("{segment}"))
            .collect::<Vec<_>>()
            .join(", ");

        println!("{segments}");

        return Ok(());
    }

    let dictionary = Dictionary::from_file(args.dict)?;
    let matches = dictionary.find_matches(args.pattern, args.strict);

    if let Some(out_file) = args.out {
        let file = File::create_new(out_file)?;
        let mut writer = BufWriter::new(file);

        for (word, PaddlerMatchResult(segments, range)) in matches {
            let start = segments[..range.start]
                .iter()
                .map(|(_, len)| *len)
                .sum::<usize>();
            let len = segments[range].iter().map(|(_, len)| *len).sum::<usize>();

            writeln!(
                writer,
                "{}, {} {} {}",
                word.orthography,
                word.surface.chars().collect::<Vec<char>>()[..start]
                    .iter()
                    .collect::<String>(),
                word.surface.chars().collect::<Vec<char>>()[start..start + len]
                    .iter()
                    .collect::<String>(),
                word.surface.chars().collect::<Vec<char>>()[start + len..]
                    .iter()
                    .collect::<String>(),
            )?;
        }

        writer.flush()?;
    } else {
        for (word, PaddlerMatchResult(segments, range)) in matches {
            let start = segments[..range.start]
                .iter()
                .map(|(_, len)| *len)
                .sum::<usize>();
            let len = segments[range].iter().map(|(_, len)| *len).sum::<usize>();

            println!(
                "{}, {} \x1b[31m{}\x1b[0m {}",
                word.orthography,
                word.surface.chars().collect::<Vec<char>>()[..start]
                    .iter()
                    .collect::<String>(),
                word.surface.chars().collect::<Vec<char>>()[start..start + len]
                    .iter()
                    .collect::<String>(),
                word.surface.chars().collect::<Vec<char>>()[start + len..]
                    .iter()
                    .collect::<String>(),
            );
        }
    }

    Ok(())
}
