# Vektoris

**AI-first, headless 3D composition, animation and previz in Rust.**

AI agents describe a shot in a declarative file: the set, the cast, what they do, and
the camera. Vektoris assembles the scene from pre-made open (CC0) assets, animates it,
checks it with spatial validators, and renders blockout-quality stills and video with
`wgpu`. The output is reference material for downstream video models, so Vektoris cares
about shape, proportion, position, motion and camera, not realistic surfaces.

> Status: early development. Nothing is usable yet; see the roadmap in
> [`docs/PLAN.md`](docs/PLAN.md).

## Documentation

- [`docs/agent-guide.md`](docs/agent-guide.md): how to use Vektoris (for AI agents and people)
- [`docs/conventions.md`](docs/conventions.md): units, axes, time, naming
- [`docs/PLAN.md`](docs/PLAN.md): design and roadmap
- [`CLAUDE.md`](CLAUDE.md): how the project is developed (coding agents)

## Building

Requires Rust (the toolchain is pinned in `rust-toolchain.toml` and installed by rustup
automatically). Developed and tested on Apple Silicon macOS (Metal). `ffmpeg` on the
PATH enables MP4 output.

```sh
scripts/gate.sh   # format check, clippy, all tests, rustdoc
```

## License

Code: dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your
option. Bundled and downloadable assets carry their own licenses (CC0), recorded in
`catalog/index.json` and `catalog/LICENSES/`.
