mod attractor;
mod color;
mod develop;
mod render;
mod rng;
mod search;

use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use clap::Parser;
use indicatif::{ProgressBar, ProgressStyle};

use develop::Look;
use render::Plan;

#[derive(Parser, Debug)]
#[command(
    name = "aster",
    version,
    about = "Turn any text into the one image that belongs to it",
    long_about = "aster derives a chaotic dynamical system from your text, searches for the most \
beautiful one it can find, and renders it in high resolution. The same text always produces the \
same image, on any machine, forever."
)]
struct Cli {
    #[arg(value_name = "TEXT")]
    text: Option<String>,

    #[arg(short, long, value_name = "FILE")]
    out: Option<PathBuf>,

    #[arg(
        short,
        long,
        default_value = "1600x1600",
        value_name = "WxH|4k|2k|hd|square"
    )]
    size: String,

    #[arg(long, value_name = "COUNT", help = "Points to trace, e.g. 40M")]
    samples: Option<String>,

    #[arg(short, long, value_name = "NAME")]
    palette: Option<String>,

    #[arg(
        long,
        default_value_t = 0,
        help = "Pick the Nth best candidate instead of the best"
    )]
    variant: usize,

    #[arg(long, default_value_t = 600, help = "How many candidates to evaluate")]
    tries: usize,

    #[arg(
        long,
        value_name = "N",
        help = "Render the N best variants into a folder"
    )]
    gallery: Option<usize>,

    #[arg(long, default_value_t = 1.0, help = "Framing zoom, >1 crops closer")]
    zoom: f64,

    #[arg(long)]
    list_palettes: bool,

    #[arg(long, help = "Suppress the progress bar")]
    quiet: bool,
}

fn parse_size(input: &str) -> Result<(usize, usize)> {
    let normalized = input.trim().to_ascii_lowercase();
    let preset = match normalized.as_str() {
        "8k" => Some((7680, 4320)),
        "4k" => Some((3840, 2160)),
        "2k" => Some((2560, 1440)),
        "hd" | "1080p" => Some((1920, 1080)),
        "square" => Some((2048, 2048)),
        "poster" => Some((3508, 4961)),
        "phone" => Some((1440, 3120)),
        _ => None,
    };
    if let Some(size) = preset {
        return Ok(size);
    }

    let (w, h) = normalized
        .split_once('x')
        .context("size must look like 1920x1080, or a preset such as 4k")?;
    let width: usize = w.trim().parse().context("bad width")?;
    let height: usize = h.trim().parse().context("bad height")?;

    if !(16..=20_000).contains(&width) || !(16..=20_000).contains(&height) {
        bail!("size must stay between 16 and 20000 pixels per side");
    }
    Ok((width, height))
}

fn parse_count(input: &str) -> Result<u64> {
    let text = input.trim().to_ascii_lowercase();
    let (digits, factor) = match text.chars().last() {
        Some('k') => (&text[..text.len() - 1], 1_000u64),
        Some('m') => (&text[..text.len() - 1], 1_000_000),
        Some('b') | Some('g') => (&text[..text.len() - 1], 1_000_000_000),
        _ => (text.as_str(), 1),
    };
    let value: f64 = digits.trim().parse().context("bad sample count")?;
    let total = (value * factor as f64) as u64;
    if total < render::CHUNKS as u64 {
        bail!("need at least {} samples", render::CHUNKS);
    }
    Ok(total)
}

fn slug(text: &str) -> String {
    let mut out = String::new();
    let mut last_dash = true;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= 32 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "aster".to_string()
    } else {
        trimmed
    }
}

fn progress(total: u64, quiet: bool) -> ProgressBar {
    if quiet {
        return ProgressBar::hidden();
    }
    let bar = ProgressBar::new(total);
    bar.set_style(
        ProgressStyle::with_template("  {bar:32.cyan/blue} {percent:>3}%  {msg}")
            .unwrap()
            .progress_chars("━━╸"),
    );
    bar.set_message("tracing");
    bar
}

#[allow(clippy::too_many_arguments)]
fn render_one(
    candidate: &search::Candidate,
    width: usize,
    height: usize,
    samples: u64,
    zoom: f64,
    gradient: &color::Gradient,
    path: &PathBuf,
    quiet: bool,
) -> Result<()> {
    let plan = Plan::new(width, height, samples, candidate.bounds, zoom);
    let bar = progress(samples, quiet);
    let canvas = render::render(&candidate.attractor, &plan, |n| bar.inc(n));
    bar.finish_and_clear();

    let look = Look::default();
    let pixels = develop::develop(&canvas, gradient, &look);

    let image = image::RgbImage::from_raw(width as u32, height as u32, pixels)
        .context("could not assemble the image buffer")?;
    image
        .save(path)
        .with_context(|| format!("could not write {}", path.display()))?;

    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.list_palettes {
        for name in color::names() {
            println!("{name}");
        }
        return Ok(());
    }

    let text = match cli.text.as_deref() {
        Some(t) if !t.trim().is_empty() => t,
        _ => bail!("give me some text: aster \"Anna & Justin, 14.02.2026\""),
    };

    let (width, height) = parse_size(&cli.size)?;
    let samples = match cli.samples.as_deref() {
        Some(s) => parse_count(s)?,
        None => ((width * height) as u64 * 14).max(4_000_000),
    };

    let palette = match cli.palette.as_deref() {
        Some(name) => color::by_name(name)
            .with_context(|| format!("unknown palette '{name}', try --list-palettes"))?,
        None => color::pick(text),
    };
    let gradient = color::Gradient::build(palette);
    let fingerprint = rng::fingerprint(text);

    println!("\n  \"{text}\"");
    println!("  fingerprint {fingerprint}");

    let started = Instant::now();

    if let Some(count) = cli.gallery {
        let candidates = search::ranked(text, cli.tries, count);
        if candidates.is_empty() {
            bail!("no stable attractor found, try --tries 2000");
        }
        let dir = cli
            .out
            .unwrap_or_else(|| PathBuf::from(format!("{}-gallery", slug(text))));
        std::fs::create_dir_all(&dir)?;

        println!(
            "  searched {} candidates, keeping the best {}\n",
            cli.tries,
            candidates.len()
        );

        for (rank, candidate) in candidates.iter().enumerate() {
            let path = dir.join(format!(
                "{:02}-{}.png",
                rank + 1,
                candidate.attractor.family_name()
            ));
            println!(
                "  {:>2}. {:<15} lyapunov {:.3}  fill {:.3}  detail {:.3}  score {:.4}",
                rank + 1,
                candidate.attractor.family_name(),
                candidate.lyapunov,
                candidate.fill,
                candidate.detail,
                candidate.score
            );
            render_one(
                candidate, width, height, samples, cli.zoom, &gradient, &path, cli.quiet,
            )?;
        }

        println!("\n  wrote {} images to {}", candidates.len(), dir.display());
        println!("  {:.1}s\n", started.elapsed().as_secs_f64());
        return Ok(());
    }

    let candidate = search::best_of(text, cli.tries, cli.variant)
        .context("no stable attractor found for this text, try --tries 2000")?;

    println!(
        "  found {} after {} candidates",
        candidate.attractor.family_name(),
        cli.tries
    );
    println!(
        "  lyapunov {:.3}   fill {:.3}   detail {:.3}   palette {}",
        candidate.lyapunov, candidate.fill, candidate.detail, palette.name
    );
    println!("  {width}x{height}, {samples} points\n");

    let path = cli
        .out
        .unwrap_or_else(|| PathBuf::from(format!("{}-{}.png", slug(text), fingerprint)));

    render_one(
        &candidate, width, height, samples, cli.zoom, &gradient, &path, cli.quiet,
    )?;

    println!(
        "  {}  ({:.1}s)\n",
        path.display(),
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_parse() {
        assert_eq!(parse_size("1920x1080").unwrap(), (1920, 1080));
        assert_eq!(parse_size("4K").unwrap(), (3840, 2160));
        assert_eq!(parse_size(" 800 x 600 ").unwrap(), (800, 600));
        assert!(parse_size("banana").is_err());
        assert!(parse_size("4x999999").is_err());
    }

    #[test]
    fn counts_parse() {
        assert_eq!(parse_count("40M").unwrap(), 40_000_000);
        assert_eq!(parse_count("1.5m").unwrap(), 1_500_000);
        assert_eq!(parse_count("250k").unwrap(), 250_000);
        assert_eq!(parse_count("100000").unwrap(), 100_000);
        assert!(parse_count("12").is_err());
    }

    #[test]
    fn slugs_stay_filename_safe() {
        assert_eq!(slug("Anna & Justin, 14.02.2026"), "anna-justin-14-02-2026");
        assert_eq!(slug("!!!"), "aster");
        assert!(slug("a".repeat(200).as_str()).len() <= 32);
    }
}
