# Faintly MCP

`faintly-mcp` is a stdio-only [Model Context Protocol](https://modelcontextprotocol.io/)
server for the existing Faintly paste API. It exposes three tools:

- `create_paste`
- `get_paste`
- `consume_paste`

It uses the sibling `faintly_cli` library for Faintly API models, URL parsing,
validation, HTTP safety, and AES-256-GCM encryption. It does not add a backend,
database, persistence, accounts, telemetry, or any other protocol.

## Install and configure

Install [faintly-mcp from crates.io](https://crates.io/crates/faintly-mcp) with Cargo
or use the [Arch Linux package](https://aur.archlinux.org/packages/faintly-mcp) with an AUR helper.

```sh
cargo install faintly-mcp --locked
# Alternatively, on Arch Linux
yay -S faintly-mcp
```

Update your MCP client configuration to run the built `faintly-mcp` binary over standard
input and output. Do not write normal logs to stdout; stdout is reserved for
MCP protocol messages.

The default endpoint is `https://faintly.cv`. If upgrading from a local
`0xbin-mcp` build, change the command to `faintly-mcp` and restart your MCP
client. For self-hosting, replace `OXBIN_URL` with `FAINTLY_URL` in the
client configuration before starting the new command.

```bash
FAINTLY_URL=https://paste.example.org faintly-mcp
```

The value must be an `http` or `https` origin with no path, query, fragment, or
credentials.

## Security and lifecycle semantics

- Plaintext pastes are unlisted, not private. Use `encrypt: true` for sensitive
  material.
- Encryption is local AES-256-GCM. The fresh 256-bit key is appended only as a
  Base64url URL fragment; Faintly never receives that fragment or plaintext.
- `get_paste` never consumes burn-after-read pastes. It returns a burn
  confirmation instead.
- `consume_paste` requires `confirm_destroy: true`, first checks burn metadata,
  and then sends exactly one irreversible consume request. Encrypted burn
  ciphertext is destroyed before a key can be verified, so a wrong or missing
  key cannot be retried.
- Missing, expired, deleted, and already-consumed pastes all map to the same
  `not_found` category.

Tool results and errors include `version: 1`. Errors use only these stable
categories: `validation`, `not_found`, `rate_limited`, `network`,
`decryption`, `service`, and `internal`. They never include raw API bodies,
paste content, encryption keys, or complete encrypted URLs.

## Development

For a source build, use Rust 1.88 or newer. Check out [Faintly CLI](https://github.com/0atxl/faintly-cli) alongside this
repository at `../faintly-cli`. Use its `faintly` package. The exact revision
tested with this adapter is pinned in [CI](.github/workflows/ci.yml).

```bash
cargo build --release
```

```bash
cargo fmt --check
cargo check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
cargo build --release
```

The HTTP integration tests bind loopback-only ports.

## Compatibility

The MCP schemas and successful results are versioned from the first release.
Changes to the Faintly API contract belong first in the `faintly` service, then in
`faintly_cli`, and only then in this MCP adapter.

## Packaging

Publish the matching `faintly` crate first. Cargo uses its registry version
outside a sibling checkout. Verify with `cargo publish --dry-run --locked`.
After publishing `faintly-mcp`, copy `packaging/aur/PKGBUILD.template` to
`PKGBUILD` in the AUR checkout. Use the released version and the crates.io
index checksum. Run `makepkg --verifysource`, `makepkg --cleanbuild` and
`makepkg --printsrcinfo > .SRCINFO` before submitting.
