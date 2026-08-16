# aster

Turn any text into the one image that belongs to it.

```
aster "Anna & Justin, 14.02.2026"
```

<p align="center">
  <img src="gallery/01.png" width="24%" />
  <img src="gallery/02.png" width="24%" />
  <img src="gallery/03.png" width="24%" />
  <img src="gallery/04.png" width="24%" />
</p>

Every text has exactly one image. Not chosen at random — derived. Run it again next
year on another machine and you get the same picture back.

## The idea

Take a rule that moves a point around the plane, for example

```
x' = sin(a·y) − cos(b·x)
y' = sin(c·x) − cos(d·y)
```

Drop a point somewhere and apply the rule two hundred million times. The point never
lands in the same place twice, yet it never escapes either. It is trapped inside a
shape that you cannot read off the formula — you can only find it by letting the point
run and counting where it has been. Bright means often visited.

That shape is called a *strange attractor*. It is not drawn, it is discovered. And the
four numbers `a, b, c, d` come from the hash of your text.

## Why the images are good

Most parameter choices are ugly: the point escapes to infinity, or collapses onto a
single dot, or smears into a featureless cloud. So aster does not just pick numbers and
render them — it **searches for beauty**, and measures it:

| Test | What it asks | Rejects |
|---|---|---|
| **Lyapunov exponent** | Do nearby points drift apart exponentially? | Boring periodic orbits |
| **Boundedness** | Does the trajectory stay finite? | Systems that blow up |
| **Fill ratio** | How much of the frame gets visited? | Empty wisps, solid blobs |
| **Shannon entropy** | Is the density rich or monotonous? | Flat, structureless smears |

Six hundred candidates across six attractor families are evaluated in parallel; only the
highest scoring one is rendered. Typically fewer than a third survive the first two tests.

## Install

Download a binary from [Releases](https://github.com/justinjd00/aster/releases), or build
it yourself:

```sh
cargo install --git https://github.com/justinjd00/aster
```

## Usage

```sh
aster "Katharina"                            # 1600×1600 next to you
aster "Berlin" --size 4k --samples 400M      # a wallpaper
aster "Marie" --size poster --palette sakura # something to print
aster "Rust" --gallery 9                     # nine variants, ranked
aster --list-palettes
```

| Flag | Meaning |
|---|---|
| `--size` | `1920x1080`, or a preset: `4k` `2k` `hd` `square` `poster` `phone` `8k` |
| `--samples` | points to trace, e.g. `200M`. More points, more detail |
| `--palette` | one of twelve, otherwise chosen from the text |
| `--variant N` | take the Nth best candidate instead of the best |
| `--tries N` | how many candidates to evaluate (default 600) |
| `--gallery N` | render the N best variants into a folder |
| `--zoom` | crop closer than the automatic framing |

## How it renders

Two hundred million points is not something you draw one at a time. Each point adds its
weight to a shared density buffer through bilinear splatting, so an eight megapixel canvas
receives roughly 800 million atomic additions — spread across every core with
[rayon](https://github.com/rayon-rs/rayon).

Turning that buffer into an image is where most attractor renderers stop being pretty.
Raw density has a brutal dynamic range: a few pixels are visited a million times, most
are visited twice. aster blends a logarithmic curve with histogram equalisation, so the
faint filaments keep their structure instead of vanishing into the background. Colour is
interpolated in [OKLab](https://bottosson.github.io/posts/oklab/) rather than sRGB, which
is why the gradients shift hue without going muddy in the middle, and a two-pass blur adds
bloom to the dense cores.

A second buffer records how fast the point was travelling when it passed through. That is
what tints the sweeping outer arcs differently from the dense inner folds.

## About determinism

The same text on the same platform gives a bit-identical PNG, always.

Across platforms the images are visually identical but not bit-identical. `sin` and `cos`
are allowed to differ in the last bit between operating systems, and a chaotic system
amplifies exactly that kind of difference. The attractor found is the same, the shape is
the same, the individual grains of light are not. Hashing, PRNG and search are all
implemented without platform-dependent floating point, so the *choice* of attractor is
stable — only the final rendering carries the noise.

## Build

```sh
cargo build --release
cargo test
cargo clippy --all-targets
```

No unsafe code, six dependencies.

## License

MIT
