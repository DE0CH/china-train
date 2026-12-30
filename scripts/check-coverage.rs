use std::{env, error::Error, path::Path, process::Command};

// Last healthy week before December 28. A partial or evicted cache must
// not lower the reference for the next crawl.
const BASELINE: u64 = 9585;

fn minimum(cached: u64) -> u64 {
    (cached.max(BASELINE) * 80).div_ceil(100)
}

fn train_count(path: &str) -> Result<u64, Box<dyn Error>> {
    let result = Command::new("jq")
        .args(["-er", ".trains | arrays | length", path])
        .output()?;
    if !result.status.success() {
        return Err(format!("Cannot read trains from {path}").into());
    }
    Ok(std::str::from_utf8(&result.stdout)?.trim().parse()?)
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let candidate = args.next().ok_or("expected timetable path")?;
    let cached = match args.next() {
        Some(path) if Path::new(&path).try_exists()? => train_count(&path)?,
        _ => 0,
    };
    let count = train_count(&candidate)?;
    let required = minimum(cached);
    println!("Timetable has {count} trains, minimum {required}");
    if count < required {
        println!("::warning::Only {count} trains, below the 80% minimum of {required}");
        std::process::exit(1);
    }
    Ok(())
}

#[test]
fn missing_or_partial_cache_keeps_the_healthy_reference() {
    assert_eq!(minimum(0), 7668);
    assert_eq!(minimum(5199), 7668);
    assert!(5199 < minimum(9585));
}

#[test]
fn larger_cache_raises_the_minimum_and_rounds_up() {
    assert_eq!(minimum(10001), 8001);
}
