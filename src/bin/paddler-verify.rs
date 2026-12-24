use std::path::PathBuf;

use clap::Parser;
use itertools::Itertools;
use paddler::dictionary::Dictionary;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    verify: PathBuf,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let (total, success, errors, error_types) = Dictionary::verify(args.verify)?;

    if total != success {
        for ((ort, surface), errors) in errors {
            println!("{ort}, {surface}, ERROR(S): {:?}", errors);
        }
        println!(
            "Success rate: {}/{}, {}%",
            success,
            total,
            success / total * 100.0
        );
        println!(
            "{:?}",
            error_types
                .into_iter()
                .sorted_by_key(|x| x.1)
                .rev()
                .collect::<Vec<_>>()
        );
    } else {
        println!("No problems parsing");
    }

    return Ok(());
}
