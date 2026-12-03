# ⬡ TelScan — Telcoin Network Block Explorer

A blockchain explorer for **Telcoin Network**, built with [Dioxus](https://dioxuslabs.com/), the Rust framework for building web apps compiled to WebAssembly.
The default build is for the Adiri testnet; `--features mainnet` builds it for mainnet (see [Network configuration](#network-configuration)).

---

## 🌐 Network Details

| Property       | Adiri testnet (default)       | Mainnet (`--features mainnet`) |
|----------------|-------------------------------|--------------------------------|
| Network        | Telcoin Network (Adiri)       | Telcoin Network                |
| Chain ID       | `2017`                        | `731`                          |
| RPC Endpoint   | `https://rpc.telcoin.network` | Set at build time (`TELSCAN_RPC_URL`) |
| Native Token   | `TEL`                         | `TEL`                          |
| EVM Compatible | Yes                           | Yes                            |

---

## ✨ Features

- **Latest Blocks** — Live feed of the most recent blocks with tx counts, miner, gas usage
- **Transaction Search** — Look up any transaction by hash, see status, value, from/to, input data
- **Address Lookup** — View TEL balance, nonce, and full ERC-20 transfer history
- **Token Transfers** — Decodes `Transfer(address,address,uint256)` ERC-20 events via `eth_getLogs`
- **Smart Search Bar** — Auto-routes based on input (block number / tx hash / address)
- **Live Status Bar** — Polls network every 12s for latest block + gas price
- **Client-side Routing** — Full SPA with deep-linkable URLs

---

## 🛠 Prerequisites

You need the following installed:

### 1. Rust + Cargo
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source ~/.cargo/env
```

### 2. Add the WASM target
```bash
rustup target add wasm32-unknown-unknown
```

### 3. Install Dioxus CLI
```bash
cargo install dioxus-cli --version 0.7.10 --locked
```
> This installs the `dx` command. It may take a few minutes to compile.

### 4. Verify everything is working
```bash
dx --version    # should print: dioxus 0.7.10
cargo --version # should print: cargo 1.xx.x
```

---

## 🚀 Running the Project

### Development (with hot reload)
```bash
cd telcoin-explorer
dx serve
```
Then open **http://localhost:8080** in your browser.

The `dx serve` command will:
- Compile your Rust code to WebAssembly
- Start a local dev server
- **Hot-reload** the app whenever you save a file

> ⏱ First compile takes 1–3 minutes as it downloads all dependencies. Subsequent reloads are fast.

### Production Build
```bash
dx build --release
```
Output goes to `target/dx/telcoin-explorer/release/web/public/`. You can deploy this folder to any static host (Netlify, Vercel, Cloudflare Pages, GitHub Pages, etc.).

---

## Network configuration

The network is fixed at build time.
`src/config.rs` compiles in one set of values (chain id, indexer URL, RPC URL and the rest), chosen by a Cargo feature.

| Network | Chain ID | Build command |
|---|---|---|
| Adiri testnet (default) | `2017` | `dx build --release` |
| Telcoin Network mainnet | `731` | `dx build --release --features mainnet` |

The testnet build needs no variables.
The mainnet build reads its URLs from environment variables at build time, and fails with an error naming the variable if a required one is missing or empty.

| Variable | Required for | Meaning |
|---|---|---|
| `TELSCAN_INDEXER_URL` | mainnet; optional on testnet | Indexer API base URL. On testnet it overrides the default `https://indexer.telscan.xyz`. |
| `TELSCAN_RPC_URL` | mainnet | Public JSON-RPC URL, offered to wallets when the header's Connect button adds the network. The app itself reads chain data from the indexer, not from this URL. |
| `TELSCAN_EXPLORER_URL` | mainnet | This explorer's own origin, offered to wallets as the block explorer URL and used for the `og:image` link. |
| `TELSCAN_STATUS_URL` | optional, mainnet only | Status page linked from the footer. No link if unset. |
| `TELSCAN_TOKEN_REGISTRY` | optional, mainnet only | TokenRegistry Lens contract address, read for the token list. No registry if unset. |

Testnet builds ignore the two optional variables and use their built-in values.
An empty variable counts as unset for the optional ones.

The build checks the format of each value it reads and fails if one breaks these rules, including a bad testnet indexer override:

- `TELSCAN_INDEXER_URL`, `TELSCAN_RPC_URL`, `TELSCAN_EXPLORER_URL` and `TELSCAN_STATUS_URL` must start with `https://` or `http://` followed by a host.
- None of them may contain whitespace, control characters, `?`, `#`, quotes or a backslash.
- `TELSCAN_INDEXER_URL`, `TELSCAN_RPC_URL` and `TELSCAN_EXPLORER_URL` must not end with `/` (the app appends paths that start with `/`). `TELSCAN_STATUS_URL` may.
- `TELSCAN_TOKEN_REGISTRY` must be `0x` followed by exactly 40 hex digits.

The build does not require `https://`, so a mainnet build can point at a local node over `http://`.
It does not check that a host exists or answers, or that the registry address holds a TokenRegistry Lens contract.

To run the testnet build against a local indexer:

```bash
TELSCAN_INDEXER_URL=http://127.0.0.1:8560 dx serve
```

### Deploying mainnet

`.github/workflows/deploy.yml` deploys the testnet build to Vercel on every push to `main`.
Mainnet has a separate workflow, `.github/workflows/deploy-mainnet.yml`, that never runs on push.
Start it from the Actions tab ("Deploy mainnet to Vercel", then "Run workflow") or with the GitHub CLI:

```bash
gh workflow run deploy-mainnet.yml --ref main
```

It deploys only from `main`; started on any other branch or tag, the job is skipped.
Its first step checks the required variables and secrets below and stops with an error naming each missing one, before any toolchain is installed.
It also stops if `VERCEL_PROJECT_ID_MAINNET` equals the testnet `VERCEL_PROJECT_ID`, so a misconfigured secret cannot deploy mainnet over testnet.
It then installs dx 0.7.10, runs `dx build --release --features mainnet`, copies `target/dx/telcoin-explorer/release/web/public/` into `.vercel/output/static/` and runs `vercel deploy --prebuilt --prod`.
A run started while another is in progress waits for it instead of cancelling it.

It needs these repository settings (Settings > Secrets and variables > Actions):

- Variables `TELSCAN_INDEXER_URL`, `TELSCAN_RPC_URL` and `TELSCAN_EXPLORER_URL` (required), and `TELSCAN_STATUS_URL` and `TELSCAN_TOKEN_REGISTRY` (optional). They are passed to the build as they are; see the variables table above.
- Secrets `VERCEL_TOKEN` and `VERCEL_ORG_ID`, shared with `deploy.yml`.
- Secret `VERCEL_PROJECT_ID_MAINNET`, the id of the mainnet Vercel project. The workflow passes it to the Vercel CLI as `VERCEL_PROJECT_ID`. It never falls back to the `VERCEL_PROJECT_ID` secret, which belongs to the testnet project.

---

## Contract verification per network

The explorer does not verify contracts itself.
The frontend looks each contract up on [Sourcify](https://sourcify.dev) under the chain id of the build (`sourcify_chain_id` in `src/config.rs`), and takes the verified status and the ABI from there.
The indexer has no verification endpoint: for contract pages it serves only `/address/{a}`, `/address/{a}/transfers`, `/tokens/{a}` and `POST /call`.
So contracts on a network can show as verified only once Sourcify supports that chain id.
Until then Sourcify answers HTTP 400 for every lookup, and the contract page shows no Sourcify panel.

| Network | Chain ID | Sourcify |
|---|---|---|
| Adiri testnet | `2017` | Supported |
| Mainnet | `731` | Not yet supported; see the steps below |

On testnet, verify with any Sourcify client, for example `forge verify-contract <addr> <path:Contract> --chain 2017 --verifier sourcify`.

### Adding mainnet (731) to Sourcify

Do these in order.
Sourcify's own instructions are at https://docs.sourcify.dev/docs/chain-support/.

1. Run a public HTTPS JSON-RPC endpoint for mainnet. Sourcify's CI probes it for liveness, and Sourcify deprecates chains that have no live RPC.
2. Open a PR to [ethereum-lists/chains](https://github.com/ethereum-lists/chains) that adds `rpc` and `explorers` entries to `_data/chains/eip155-731.json`. Both are empty today. Sourcify takes a chain's public RPCs from this list when no others are configured, and the next step configures none.
3. Open a PR to [sourcifyeth/sourcify-chains](https://github.com/sourcifyeth/sourcify-chains) from a branch named `add-chain-731` (its "Test New Chain" workflow reads the chain id from the branch name). The PR adds one entry to `additional-chains.json`:

   ```json
   "731": { "sourcifyName": "Telcoin Network" }
   ```

   Do not edit `sourcify-chains-default.json`. It is generated, and hand edits are overwritten. No test contract is needed: the mainnet genesis already has Multicall3, CreateX and the Safe v1.4.1 proxy factory at their canonical addresses, and Sourcify's CI detects them.
4. Wait until https://sourcify.dev/server/chains lists 731 as supported. Merging the PR is not enough on its own: Sourcify's generator then opens a second PR that regenerates the chain list, and the chain goes live once that PR merges and the Sourcify servers restart.
5. Deploy the mainnet frontend (built with `--features mainnet`, which sets the Sourcify chain id to 731).
6. Smoke test. Verify a deployed contract:

   ```bash
   forge verify-contract <addr> <path:Contract> --chain 731 --verifier sourcify
   ```

   Then open the contract's page in the explorer and check that it shows the Verified chip and loads the ABI without one being pasted in.

---

## 📁 Project Structure

```
telcoin-explorer/
├── Cargo.toml              # Rust dependencies
├── Dioxus.toml             # Dioxus build config
├── assets/
│   └── main.css            # All styles (retro terminal theme)
└── src/
    ├── main.rs             # App entry point + root component
    ├── router.rs           # URL routes definition
    ├── components/
    │   ├── mod.rs
    │   ├── header.rs       # Top nav + search bar
    │   ├── status_bar.rs   # Live network stats strip
    │   └── loading.rs      # Loading spinner + error box
    ├── pages/
    │   ├── mod.rs
    │   ├── home.rs         # Dashboard: latest blocks + txs
    │   ├── block.rs        # Block detail page
    │   ├── transaction.rs  # Transaction detail page
    │   ├── address.rs      # Address: balance + ERC-20 transfers
    │   └── not_found.rs    # 404 page
    └── services/
        ├── mod.rs
        └── rpc.rs          # Telcoin JSON-RPC client + data types
```

---

## 🔌 How the RPC Client Works

All blockchain data is fetched in `src/services/rpc.rs` using standard **Ethereum JSON-RPC** calls over HTTP (Telcoin Network is EVM-compatible):

| Function                  | RPC Method                    | Used For                        |
|---------------------------|-------------------------------|----------------------------------|
| `get_block_number()`      | `eth_blockNumber`             | Latest block + status bar        |
| `get_block_by_number()`   | `eth_getBlockByNumber`        | Block detail page                |
| `get_latest_blocks(n)`    | `eth_getBlockByNumber` × n    | Home page block list             |
| `get_transaction()`       | `eth_getTransactionByHash`    | Transaction detail               |
|                           | `eth_getTransactionReceipt`   | Transaction success/fail status  |
| `get_balance()`           | `eth_getBalance`              | Address TEL balance              |
| `get_tx_count()`          | `eth_getTransactionCount`     | Address nonce                    |
| `get_token_transfers()`   | `eth_getLogs`                 | ERC-20 Transfer events           |
| `get_gas_price()`         | `eth_gasPrice`                | Status bar gas display           |

---

## 🔍 Search Routing Logic

The search bar in `src/components/header.rs` auto-routes based on your input:

| Input Format            | Routed To          |
|-------------------------|--------------------|
| `0x` + 64 hex chars     | Transaction page   |
| `0x` + 40 hex chars     | Address page       |
| All digits              | Block number page  |
| Anything else           | Transaction page   |

---

## 🎨 Design

The UI uses a **retro terminal / green-on-black CRT aesthetic** with:
- **JetBrains Mono** monospace font for data
- **Syne** display font for headings
- Amber + green on near-black palette
- CSS scanline overlay for atmosphere
- Dot-grid background
- Animated hex logo + pulsing network status dot
- Zero external UI framework dependencies — pure CSS

---

## 🧩 Extending the Explorer

### Add a new page
1. Create `src/pages/mypage.rs` with a `#[component] pub fn MyPage() -> Element`
2. Add `pub mod mypage;` to `src/pages/mod.rs`
3. Add a route variant to `src/router.rs`:
   ```rust
   #[route("/mypath/:param")]
   MyPage { param: String },
   ```
4. Link to it anywhere with:
   ```rust
   Link { to: Route::MyPage { param: "value".to_string() }, ... }
   ```

### Add a new RPC call
Add a new `async fn` in `src/services/rpc.rs` following the existing patterns:
```rust
pub async fn get_something(param: &str) -> Result<MyType, String> {
    let raw: RawType = rpc_call("eth_someMethod", serde_json::json!([param])).await?;
    // transform raw -> MyType
    Ok(...)
}
```

### Add token name/symbol resolution
In `src/services/rpc.rs`, implement `get_token_info(contract_address)` using `eth_call` with the ERC-20 `name()` and `symbol()` function selectors:
- `name()` selector: `0x06fdde03`
- `symbol()` selector: `0x95d89b41`

---

## 🐛 Troubleshooting

**`dx` command not found**
```bash
export PATH="$HOME/.cargo/bin:$PATH"
```

**WASM target missing**
```bash
rustup target add wasm32-unknown-unknown
```

**Compile errors about `js-sys` or `web-sys`**
These are WASM-only crates. Make sure you are building with `dx serve` (not `cargo run`).

**CORS errors in browser console**
Telcoin's RPC endpoint allows cross-origin requests. If you see CORS errors, check your browser extensions or try a different browser.

**Blank page after `dx serve`**
Check the browser console (F12) for errors. The most common cause is a panic in WASM — the error message will tell you exactly where.

---

## 📦 Key Dependencies

| Crate              | Purpose                              |
|--------------------|--------------------------------------|
| `dioxus`           | UI framework (React-like, Rust)      |
| `dioxus-router`    | Client-side SPA routing              |
| `gloo-net`         | HTTP requests from WASM              |
| `gloo-timers`      | Async timers (polling)               |
| `serde` / `serde_json` | JSON serialization               |
| `wasm-bindgen`     | Rust ↔ JavaScript bridge            |
| `js-sys`           | JS standard library access (Date)    |
| `wasm-logger`      | Logging to browser console           |

---

## 📄 License

MIT — build whatever you want with this.
