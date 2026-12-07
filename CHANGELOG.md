# Changelog

User-visible changes only. Feature PRs add their lines under `## Unreleased`; the release PR dates the heading.

## Unreleased

- Project scaffold and autonomous harness. No released functionality yet.
- Documentation: README and docs index now explain why OpenCDR exists; TESTING_PLAN.md gains a proposed set of wide-gamut and HDR colour stories awaiting owner validation.
- Documentation: HDR input (PQ, HLG) and tone mapping are deferred past 0.1.x by owner decision #258; PQ and HLG input is refused as `unsupported-color`, and the `tone_mapping` setting accepts only `none`.
- CLI: the `opencdr` command provides `disarm`, `budget` and `help`. It reads standard input, writes standard output or `-o FILE`, and uses exit codes 0 to 4 (`0` disarmed, `2` usage error, `3` rejected, `4` internal error). Policy comes from flags, from `--policy policy.toml`, or from several alternatives joined with `--or` and named with `--name`.
- Rust, Python and Node: the Rust crate exposes `opencdr::disarm` and an `Engine` that takes a typed `Policy`. The Python and Node packages return the same results: a rejection is returned with a `status`, and a usage error is raised.
- Images: PNG in and PNG out. The decoder reads every colour type, 16-bit and interlaced PNG, fits the image into the target box without enlarging it, applies EXIF orientation, and drops metadata by group, reporting how many fields it dropped. The encoder writes 8-bit and 16-bit PNG and is APNG-capable; APNG input is refused, not decoded.
- Rejections name what happened (a stable code), why (the limit or rule and its value) and what to change (the exact flag or policy key). They never echo input bytes.
- Hostile-decoder protection: a verifier written in Lean checks every frame before the encoder sees it, so the output is rebuilt from a verified intermediate representation.
- Policy keys shipped in this release: `kind`, `max_dimensions`, `max_pixels`, `oversize`, `channels`, `bit_depth`, `background`, `metadata`, `metadata_groups`, `tone_mapping` (`none` only) and `output_format` (`png` only).
- Refused in this release: WebP, JPEG and TIFF output; Display P3 PNG output; ICC profiles and non-sRGB colour sources; `metadata = "keep"` with PNG output and `metadata = "external"`; HDR input; APNG decoding.
- An image with no `output_format` is written as PNG, the first output this build offers that holds it (`webp`, `png`, `jpeg`, `tiff`, in that order). Lossy WebP becomes the default once its trust gate passes, with no change to the command. The run prints a `note[output]` line on standard error that names the format written, so the documented first command works as written (#295).
- CLI: the command line is parsed by clap. Every policy flag is generated from the policy's own key table, so `--key value` and `--key=value` are both accepted. A mistyped key or command names the one it means, a flag typed before its command names the command that takes it, and usage errors name the flag or value at fault. Usage-error wording is new or reworded for `--lossless` followed by another word, a value given to a flag that takes none, and a bare `opencdr` (now `no command given`) (#294). `opencdr completions bash|zsh|fish` prints a completion script (#294).
- CLI: a global `--color auto|always|never` colours errors, notes and hints on a terminal; `NO_COLOR`, `CLICOLOR`, `CLICOLOR_FORCE` and `TERM=dumb` are honoured, and a pipe or a file is never coloured. Usage errors list their valid values on a `valid:` row, an unknown option names the help that lists its options, and the plain text of a rejection is unchanged (#294).
