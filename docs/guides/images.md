# Images

Disarm a photo under a size and kind constraint, then see what each constraint does to it.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr disarm upload.bin -o clean.webp --allow image --max-dimensions 2048x2048
    $ opencdr budget image 4000x3000
    ```

=== "Python"

    ```console
    $ uv add opencdr
    ```

    ```python
    from pathlib import Path
    from opencdr import Policy, disarm
    clean = disarm(Path("upload.bin").read_bytes(), Policy(allow={"image"}, max_dimensions=(2048, 2048)))
    ```

=== "Node"

    ```console
    $ npm install opencdr
    ```

    ```js
    import { disarm } from "opencdr";
    import { readFile } from "node:fs/promises";
    const clean = await disarm(await readFile("upload.bin"), { allow: ["image"], maxDimensions: [2048, 2048] });
    ```

=== "Rust"

    ```console
    $ cargo add opencdr
    ```

    ```rust
    // inside fn main() -> Result<(), Box<dyn std::error::Error>>
    use opencdr::{disarm, Kind, Policy};
    let policy = Policy::builder().allow(Kind::Image).max_dimensions(2048, 2048).build()?;
    let clean = disarm(&std::fs::read("upload.bin")?, &policy)?;
    ```

!!! warning "Nothing is released yet"
    Commands and keys are the design target. Treat them as illustrative until the first release settles them.

## How an image moves through OpenCDR

```mermaid
flowchart LR
  in["input bytes"] --> dec["decoder VM<br/>no capabilities"] --> ir["IR frames"] --> ver{{"verifier"}}
  ver --> enc["encoder VM<br/>no capabilities"] --> out["output: a fresh image"]
  ver -. "violation" .-> rej["Rejected(code)"]
```

The decoder is treated as compromised as soon as it reads the input, so everything it emits passes the verifier first, and the encoder sees only verified IR. OpenCDR decodes and rebuilds from a verified intermediate representation: the output depends only on the verified IR and your policy. It does not classify the picture or the file.

## Fit or reject

An image larger than the box is fitted by default: decoded at the target size, never enlarged, aspect ratio kept, and the result reports `fitted` (reported by the decoder, not verified). By default, a large image is stopped only by the memory, time and size limits, never by its dimensions as such; a whole-frame input over the memory budget is `memory-exceeded`. `--max-pixels` bounds each page the same way.

```console
$ opencdr disarm photo.png -o clean.webp --allow image --max-dimensions 2048x2048
note[fitted]: image is 4000x3000, written at 2048x1536
$ opencdr disarm photo.png -o clean.webp --allow image --max-dimensions 2048x2048 --oversize reject
error[dimensions-exceeded]: image is 4000x3000, the policy allows at most 2048x2048
  change: --oversize fit or a larger --max-dimensions
```

The `note[fitted]` line goes to stderr and its wording is illustrative. The first run exits `0`; with `--oversize reject` the second exits `3`.

## Kinds, animation and pages

Inputs are PNG, JPEG, GIF, WebP, BMP and baseline TIFF. A kind missing from `--allow` is refused before any decoding (`kind-not-allowed`). HEIC, HEIF and AVIF are recognised and refused with `unsupported-format`, before any decoder runs.

Animation and pages are accepted or refused, never cut. Animated GIF, WebP or APNG is refused by default (`--animation reject`, `animation-not-allowed`). `--animation keep` keeps every frame, fitted to the box, in animated WebP (the default output) or animated PNG (`--output-format png`); with TIFF output it is `output-not-available` naming `animation`. A multi-page TIFF is refused by default (`--pages reject`, `pages-not-allowed`). `--pages all` keeps every page, each fitted separately, in a multi-page TIFF (`--output-format tiff`); any other output is `output-not-available` naming `pages`. TIFF output ships only after its encoder passes its trust gate; until then it refuses with `output-not-available`. There is no frame or page cap: fuel, memory and the byte caps bound them.

!!! note "iPhone photos"
    iPhones save HEIC unless the phone is set to "Most Compatible" (Settings, Camera, Formats). OpenCDR does not decode HEIC, so such a file is refused with `unsupported-format`; send a JPEG or PNG.

## Alternatives in order

`disarm` takes one policy or a list of policies (a single policy is a list of one; Rust takes `&Policy` or `&[Policy]`). The first alternative that accepts the input wins; fitting counts as accepting, and the result then reports `fitted`. `matched` names the winner by `position` and `name`. The example from the [policy page](../policy.md) is `photo` (images up to 2000×2000, as WebP), then `scan` (every page, as a multi-page TIFF, at most 4 MiB of output). Until TIFF output ships, `scan` refuses with `output-not-available`.

```console
$ opencdr disarm upload.bin -o clean --allow image --max-dimensions 2000x2000 --name photo --or --allow image --pages all --output-format tiff --max-output-bytes 4MiB --name scan
note[matched]: alternative 1 (photo)
$ opencdr disarm bundle.tif -o clean --allow image --max-dimensions 2000x2000 --name photo --or --allow image --pages all --output-format tiff --max-output-bytes 4MiB --name scan
error[no-alternative-accepted]: none of the 2 alternatives accepts this input
  1 photo: pages-not-allowed: the input has several pages, pages = reject
    change: --pages all with --output-format tiff, once TIFF output ships
  2 scan: output-bytes-exceeded: the output would exceed 4MiB, max_output_bytes = 4MiB
    change: raise --max-output-bytes on alternative 2 (scan)
```

A JPEG is matched by `photo` (the note is illustrative). The three-page `bundle.tif` is refused by both alternatives, and `reasons` in the rejection carries one entry per alternative.

## Channels, colour and depth

By default the output keeps the source's alpha if it has one, else RGB, at 8 bits in sRGB. `--channels` takes `gray`, `gray-alpha`, `rgb` or `rgba`; `--bit-depth 16` and `--color-space display-p3` set depth and colour space. A combination the output cannot hold is `output-not-available` naming the key: 16-bit depth or gray channels with WebP. Where the source has alpha and the chosen channels have none, `--background #RRGGBB` (white by default) is composited in, and the result reports `background_applied`; `--background reject` refuses instead with `alpha-not-allowed`.

## Metadata and orientation

`--metadata none` is the default: only pixels leave, and EXIF, XMP, IPTC, comments, GPS, thumbnails, text chunks and trailing data are dropped. `keep` writes 14 allow-listed fields into the file: camera make and model, lens, artist, copyright, description, capture time and UTC offset, exposure time, f-number, ISO, focal length, GPS position and altitude. `external` returns the same fields typed, in a sidecar (`--metadata-out fields.json`), beside a file that carries none; stdout carries only image bytes.

Every text field that survives is NFC UTF-8 with no control, bidi-override, invisible, private-use, unassigned or noncharacter code point; direction marks, isolates and joiners are allowed in their context. A field that fails is dropped, never rewritten, and the image is still written. This protects the machine reading the file, not a human reader: confusable or mixed-script text passes, so escape your own output. EXIF orientation is applied to the pixels, and the output carries no orientation tag, so no viewer rotates it again.

## Output format

The output is lossy WebP at quality 70 by default. `--lossless` selects lossless WebP; `--output-format png` or `tiff` selects those, and both can hold 16-bit and greyscale output. `--quality` (1 to 100) applies to lossy WebP only: with `png`, `tiff` or `--lossless` it is a usage error. The extension does not choose the format: `-o clean.png` still writes WebP unless `--output-format png` is set. The result's `encoder` names the encoder and its version.

!!! note "What this does not cover"
    Bugs in the verifier, the encoder, the WASM runtime or the host glue; a decoder that emits a convincing but wrong picture; and any format outside the safe subset, which is rejected.

## Where next

- [Policy](../policy.md): every key, its default, its values, and the alternatives.
- [Rejections](../reference/rejections.md): every code and exit status, with the change that fixes it.
- [Quickstart](../quickstart.md): the three commands from the shell and from each library.
- [Resources](../reference/resources.md): the memory and fuel each image size needs.
