# Changelog

All notable changes to the Karlsen node will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [3.3.2] - 2026-12-30

Stability and hardening release. **All node operators are advised to upgrade.**
There are no consensus rule changes and no hard fork: v3.3.2 accepts the same blocks as v3.3.x
nodes, the data directory format is unchanged and no resync is required. Checks of the data
received during the initial headers sync (proof, trusted data, past pruning points) are stricter.

### Fixed
- **`addresses`**: malformed address payloads return an error to the caller.
- **`mempool`**: transactions referring to an impossible parent output and coinbase
  transactions are rejected with dedicated errors.
- **`mempool`**: removed an unused UTXO index which wasted memory and tracked wrong outpoints.
- **`p2p`**: arithmetic over peer-supplied timestamps and scores is saturating.
- **`ibd`**: headers of the pruning proof, trusted data and past pruning points are now fully
  validated before use, including the version expected by their DAA score, parents, blue work
  order and score bounds.
- **`consensus`**: queries over pruned blocks return `MissingData` errors.
- **`consensus`**: storage mass calculation handles mean input values below one sompi.
- **`txscript`**: output index errors report the number of outputs rather than inputs.
- **`addressmanager`**: ban expiration tolerates backward system clock changes.
- **`wrpc-client`**: the default public node resolver is now `https://ping.karlsencoin.org`. The previous
  resolvers are no longer reachable.
- **`wallet`**: the default node address uses the Karlsen wRPC port 43110 instead of 17110.
- **`cli`**: address, block and transaction links open `explorer.karlsencoin.org`.
- **`wasm`**: the `get-block-reward.js` example loads the Karlsen SDK and defaults to a recent block.
- Documentation and package metadata link to the `karlsencoin` GitHub organization.

### Security
- **`consensus`**: headers below the pruning point are rejected before their GHOSTDAG data is computed.
- **`ibd`**: GHOSTDAG data and coinbase payloads of trusted blocks are validated on import.
- **`p2p`, `grpc`**: the message size limit now also applies to the decompressed size
  (tonic 0.12.3 with a backport from 0.14, see `vendor/tonic`).
- **`p2p`**: inbound handshakes run in their own task and are limited to 32 in total and 2 per IP.
- **`p2p`**: inbound connections from banned addresses are refused.
- **`rpc`**: malformed Borsh addresses and `scriptPublicKey` JSON objects return an error.
- Updated the `h2` HTTP/2 library used by the P2P and gRPC servers to 0.4.21 (RUSTSEC-2026-0258).

### Ported from rusty-kaspa
- #980, #1053 (partial), #1096, #1137, #1138 (partial), #1160, #1179 (partial).
  See `docs/decisions/2026-12-28-v3.3.2-upstream-sweep.md`.

### Changed
- **`karlsend`**: a warning is logged at startup when gRPC listens on all network interfaces because
  `--rpclisten` was not set. The default itself is unchanged. Use `--rpclisten=127.0.0.1` to accept
  local connections only, or `--rpclisten=0.0.0.0` to keep it open and hide the warning.
- **`connectionmanager`**: the built-in fallback peers, used when the DNS seeders do not answer, were updated:
  four unreachable nodes were replaced. Their log lines no longer show a location.
- Workspace version now matches the release tag (v3.3.1 binaries reported 3.3.0).

## [3.2.0] - 2026-06-17

Foundations release. Focused on build/ops infrastructure, MSRV modernization,
and consensus/RPC correctness fixes on top of the v3.1.1 patched baseline.

### Added
- **RocksDB preset system** with HDD-optimized profile, selectable via configuration
  for operators running on spinning disks or constrained I/O environments.
- **Environment-variable overrides for karlsend CLI arguments**, enabling cleaner
  systemd/Docker deployments without long ExecStart lines.
- **Dockerfiles** for `karlsend`, `karlsen-wallet`, `simpa`, and `rothschild`,
  providing reproducible container builds for all primary workspace binaries.
- **CONTRIBUTING.md** documenting branch model, commit conventions, and the
  patch-staging workflow used by the Karlsen fork.

### Changed
- **MSRV bumped to Rust 1.88.0** (from 1.75.0). Required for newer dependency
  versions and modern lint coverage. Builders must update their toolchain.
- **`consensusmanager`**: extracted `reset_handlers` logic into a public method
  so external components can trigger reset paths without duplicating internals.

### Fixed
- **`consensus`**: `estimate_block_count` now uses `saturating_sub` to prevent
  arithmetic overflow on edge-case DAG states.
- **`rpc`**: `GetBlocks` now filters the sink anticone to prevent duplicate
  hashes from being returned to clients.
- **`wallet-wasm`**: dropped `Eq` derive that became incompatible with newer
  `wasm-bindgen` `JsValue`, unblocking WASM builds on the updated toolchain.

### Deferred to v3.3.0
The following workstreams were scoped out of this release and remain staged as
patches under `/root/kaspa-prs/` for the next cycle:
- 5.2 — BPS-aware feerate estimator (`target_time_per_block_seconds`).
- 5.3 — Frontier BPS constructor and mempool sampling adjustments.
- 5.4 — Related mempool/transactions-pool follow-ups.

## [3.1.1] - 2026-06 (baseline)

Patched baseline imported from upstream rusty-karlsen v3.1.1. See prior release
notes for details.

[3.3.2]: https://github.com/karlsencoin/rusty-karlsen/releases/tag/v3.3.2
[3.2.0]: https://github.com/karlsencoin/rusty-karlsen/releases/tag/v3.2.0
[3.1.1]: https://github.com/karlsencoin/rusty-karlsen/releases/tag/v3.1.1
