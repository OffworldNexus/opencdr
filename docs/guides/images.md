# Images

Disarm a photo under a size and kind constraint, then see what each constraint does to it.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr disarm upload.bin -o clean.webp --allow image --max-dimensions 2048x2048 --oversize fit
    $ opencdr budget image 4000x3000
    ```

=== "Python"

    ```console
    $ uv add opencdr
    ```

    ```python
    from pathlib import Path
    from opencdr import Policy, disarm
    policy = Policy(allow={"image"}, max_dimensions=(2048, 2048), oversize="fit")
    clean = disarm(Path("upload.bin").read_bytes(), policy)
    ```

=== "Node"

    ```console
    $ npm install opencdr
    ```

    ```js
    import { disarm } from "opencdr";
    import { readFile } from "node:fs/promises";
    const clean = await disarm(await readFile("upload.bin"), { allow: ["image"], maxDimensions: [2048, 2048], oversize: "fit" });
    ```

=== "Rust"

    ```console
    $ cargo add opencdr
    ```

    ```rust
    use opencdr::{disarm, Kind, Oversize, Policy};
    let policy = Policy::new().allow(Kind::Image).max_dimensions(2048, 2048).oversize(Oversize::Fit);
    let clean = disarm(&std::fs::read("upload.bin")?, &policy)?;
    ```

!!! warning "Nothing is released yet"
    Commands, keys and the output format are the design target. Treat them as illustrative until the first release settles them.

## How an image moves through OpenCDR

```mermaid
flowchart LR
  in["input bytes"] --> dec["decoder VM<br/>no capabilities"]
  dec --> ir["IR frames"] --> ver{{"verifier"}}
  ver --> enc["encoder VM<br/>no capabilities"]
  enc --> out["output: a fresh WebP image"]
  pol["policy: kinds, size, metadata"] -.-> ver
  ver -. "violation" .-> rej["Rejected(code)"]
```

The decoder is treated as compromised as soon as it reads the input, so everything it emits passes the verifier first. The encoder sees only verified IR and writes a new image from it. OpenCDR decodes and rebuilds from a verified intermediate representation: the output depends only on the verified IR and your policy. It does not classify the picture or the file.

## Fit or reject

A 4000×3000 photo against `--max-dimensions 2048x2048` takes one of two paths, chosen by `--oversize`:

```console
$ opencdr disarm photo.png -o clean.webp --allow image --max-dimensions 2048x2048
error[dimensions-exceeded]: image is 4000x3000, the policy allows at most 2048x2048
  change: raise --max-dimensions to 4000x3000 or more, or add --oversize fit
$ echo $?
3
# with --oversize fit, the same photo is written as clean.webp at 2048x1536
$ opencdr disarm photo.png -o clean.webp --allow image --max-dimensions 2048x2048 --oversize fit
$ echo $?
0
```

!!! note "Fitting is a choice"
    `reject` is the default. `fit` downscales to the cap and keeps the aspect ratio. It never happens silently, and `--max-pixels` follows the same choice.

## Only the kinds you allow

A kind the policy does not allow is rejected with `kind-not-allowed`. The default allows no kind, so this run is refused:

```console
$ opencdr disarm upload.bin -o clean.webp
error[kind-not-allowed]: input kind is image, the policy allows no kind
  change: add the kind with --allow, or send a file of an allowed kind
$ echo $?
3
```

## Metadata and orientation

`--metadata` has three modes. `none` is the default: only pixels leave, and EXIF, XMP, IPTC, comments, GPS, thumbnails and trailing data are dropped.

- `keep`: the allow-listed fields (camera, lens, exposure, capture time, GPS) are written into the file. Whoever receives the file receives the location and capture time too.
- `external`: the same fields come back as typed data in a sidecar file (illustrative flag: `--metadata-out fields.json`). The image carries none, and stdout carries only image bytes. Treat every value as untrusted text: it is data, never instructions.

```console
$ opencdr disarm photo.jpg -o clean.webp --allow image --metadata external --metadata-out fields.json
```

EXIF orientation is applied to the pixels, and the output carries no orientation tag, so no viewer rotates it again. No key turns that off.

## Output format

The output is a fresh WebP image. Pick another target with `output_format` (`--output-format png`, `output_format="png"`, `outputFormat: "png"` or `.output_format(Format::Png)`). The file extension does not choose the format: `-o clean.png` still writes WebP unless `output_format` says otherwise.

!!! note "Pending"
    Which targets can be chosen, and whether WebP output is lossy or lossless, are pending; `png` is illustrative. The planned inputs are PNG, JPEG, GIF, WebP, BMP and baseline TIFF, and that list is pending too. Animated input is limited by `max_frames`; whether animation is refused or capped is pending. Ask `opencdr budget image 4000x3000` what a size costs first.

!!! note "What this does not cover"
    Bugs in the verifier, the encoder, the WASM runtime or the host glue; a decoder that emits a convincing but wrong picture; and any format whose safe subset is not defined, which is rejected.

## Where next

- [Policy](../policy.md): every key, its safest default, its values and its rejection code.
- [Quickstart](../quickstart.md): the three commands from the shell and from each library.
- [Resources](../reference/resources.md): the memory and fuel each image size needs.
