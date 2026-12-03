// src/config.rs
// Build-time network configuration. One `NETWORK` constant is compiled in,
// chosen by Cargo feature:
//
//   default              Adiri testnet (chain 2017).
//   --features mainnet   Telcoin Network mainnet (chain 731). These variables
//                        must be set and non-empty at build time, or the build
//                        fails with a message naming the missing one:
//                          TELSCAN_INDEXER_URL   indexer API base URL
//                          TELSCAN_RPC_URL       public JSON-RPC URL
//                          TELSCAN_EXPLORER_URL  this explorer's own origin
//                        Optional: TELSCAN_STATUS_URL (footer status link) and
//                        TELSCAN_TOKEN_REGISTRY (TokenRegistry Lens address).
//
// On testnet, TELSCAN_INDEXER_URL overrides the default indexer, e.g.
// `TELSCAN_INDEXER_URL=http://127.0.0.1:8560 dx serve` for a local indexer.
// An empty variable counts as unset for the optional ones.
//
// The indexer, RPC, explorer and status URLs need an https:// or http://
// scheme and a host, and may not contain whitespace, control characters, ?,
// #, quotes or backslashes. All but the status URL may not end with a slash
// (paths are appended to them). The TokenRegistry Lens address must be 0x
// and 40 hex digits. The build fails otherwise.
//
// Values that are the same on every network (NATIVE_TOKEN,
// CONSENSUS_REGISTRY, NATIVE_TEL_TRANSFER_MARKER, EPOCH_DURATION_HOURS) stay
// in services::rpc.

/// Values that differ between networks. Every field is usable in `const`
/// items and in `format!`.
#[derive(Clone, Copy, Debug)]
pub struct NetworkConfig {
    /// Indexer API base URL; request paths are appended to it (rpc.rs `INDEXER_URL`, contract.rs `/call`).
    pub indexer_url: &'static str,
    /// `indexer_url` without the scheme, shown as the data source on the home page (home.rs).
    pub indexer_label: &'static str,
    /// EIP-155 chain id (rpc.rs `CHAIN_ID`, shown by status_bar.rs).
    pub chain_id: u64,
    /// `chain_id` in hex for wallet_switchEthereumChain / wallet_addEthereumChain (header.rs `CHAIN_ID_HEX`).
    pub chain_id_hex: &'static str,
    /// Chain name passed to wallet_addEthereumChain (header.rs `CHAIN_NAME`).
    pub chain_name: &'static str,
    /// Short network name: header badge, footer subtitle, meta descriptions, home and epochs stat cards.
    pub badge: &'static str,
    /// Public JSON-RPC URL passed to wallet_addEthereumChain (header.rs `RPC_URL`).
    pub rpc_url: &'static str,
    /// `rpc_url` without the scheme, shown in the status bar (status_bar.rs).
    // No page mounts StatusBar, so rustc sees this field as never read.
    #[allow(dead_code)]
    pub rpc_label: &'static str,
    /// Explorer origin passed as blockExplorerUrls to wallet_addEthereumChain (header.rs `EXPLORER_URL`).
    pub explorer_url: &'static str,
    /// Absolute og:image URL (layout.rs).
    pub og_image_url: &'static str,
    /// Faucet link in the header nav and mobile menu; `None` hides both (header.rs).
    pub faucet_url: Option<&'static str>,
    /// Status page link in the footer; `None` hides it (footer.rs).
    pub status_url: Option<&'static str>,
    /// Chain id Sourcify files this network under: API lookup (rpc.rs `SOURCIFY_CHAIN_ID`) and repo link (contract.rs).
    pub sourcify_chain_id: u64,
    /// TokenRegistry Lens address read for the token list (rpc.rs `TOKEN_REGISTRY_LENS`); `None` = no registry.
    pub token_registry_lens: Option<&'static str>,
    /// Required validator stake, amount without the unit, e.g. "1,000,000" (rpc.rs `VALIDATOR_STAKE_REQUIRED`, validators.rs); `None` = not known for this network.
    pub validator_stake: Option<&'static str>,
}

#[cfg(not(feature = "mainnet"))]
pub const NETWORK: NetworkConfig = {
    let indexer_url = match non_empty(option_env!("TELSCAN_INDEXER_URL")) {
        Some(url) => url,
        None => "https://indexer.telscan.xyz",
    };
    let rpc_url = "https://rpc.telcoin.network";
    NetworkConfig {
        indexer_url,
        indexer_label: strip_scheme(indexer_url),
        chain_id: 2017,
        chain_id_hex: "0x7E1",
        chain_name: "Telcoin Network Adiri Testnet",
        badge: "Adiri Testnet",
        rpc_url,
        rpc_label: strip_scheme(rpc_url),
        explorer_url: "https://www.telscan.xyz",
        // Apex host (no www), unlike explorer_url.
        og_image_url: "https://telscan.xyz/assets/telcoin-logo.svg",
        faucet_url: Some("https://www.telcoin.network/faucet"),
        status_url: Some("https://status.telscan.xyz/"),
        sourcify_chain_id: 2017,
        token_registry_lens: Some("0xDF31403EBCB5eA4Bd32BB499a8a27967DAA882A3"),
        validator_stake: Some("1,000,000"),
    }
};

/// `env!` with an error that names the variable and the feature needing it.
/// A variable that is set but empty fails the build with the same message.
/// The `@literal` form skips that check and expands to a string literal, for
/// use inside `concat!`.
#[cfg(feature = "mainnet")]
macro_rules! required_env {
    (@literal $var:literal, $what:literal) => {
        env!($var, required_env!(@message $var, $what))
    };
    (@message $var:literal, $what:literal) => {
        concat!(
            $var,
            " must be set to ",
            $what,
            " when building with --features mainnet"
        )
    };
    ($var:literal, $what:literal) => {{
        let value = required_env!(@literal $var, $what);
        assert!(!value.is_empty(), required_env!(@message $var, $what));
        value
    }};
}

/// `explorer_url!()` reads TELSCAN_EXPLORER_URL through `required_env!`;
/// `explorer_url!(@literal)` gives the string literal `concat!` needs.
#[cfg(feature = "mainnet")]
macro_rules! explorer_url {
    ($(@$form:ident)?) => {
        required_env!(
            $(@$form)? "TELSCAN_EXPLORER_URL",
            "this explorer's own origin (scheme, no trailing slash)"
        )
    };
}

#[cfg(feature = "mainnet")]
pub const NETWORK: NetworkConfig = {
    let indexer_url = required_env!(
        "TELSCAN_INDEXER_URL",
        "the indexer API base URL (scheme, no trailing slash)"
    );
    let rpc_url = required_env!(
        "TELSCAN_RPC_URL",
        "the public JSON-RPC URL (scheme, no trailing slash)"
    );
    NetworkConfig {
        indexer_url,
        indexer_label: strip_scheme(indexer_url),
        chain_id: 731,
        chain_id_hex: "0x2db",
        chain_name: "Telcoin Network",
        badge: "Mainnet",
        rpc_url,
        rpc_label: strip_scheme(rpc_url),
        explorer_url: explorer_url!(),
        og_image_url: concat!(explorer_url!(@literal), "/assets/telcoin-logo.svg"),
        faucet_url: None,
        status_url: non_empty(option_env!("TELSCAN_STATUS_URL")),
        sourcify_chain_id: 731,
        token_registry_lens: non_empty(option_env!("TELSCAN_TOKEN_REGISTRY")),
        validator_stake: None,
    }
};

// Evaluated on every build, so a bad value fails the build instead of the
// first request. Evaluating NETWORK runs strip_scheme on the indexer and RPC URLs.
const _: () = {
    let network = NETWORK;
    strip_scheme(network.explorer_url);
    // Only linked to, never appended to, so a trailing slash is fine.
    if let Some(url) = network.status_url {
        check_url(url);
    }
    if let Some(address) = network.token_registry_lens {
        assert!(
            is_address(address),
            "token_registry_lens (TELSCAN_TOKEN_REGISTRY) must be 0x followed by 40 hex digits"
        );
    }
    assert!(
        hex_value(network.chain_id_hex) == network.chain_id,
        "chain_id_hex does not match chain_id"
    );
};

/// An `option_env!` value, with an empty string read as unset.
const fn non_empty(value: Option<&'static str>) -> Option<&'static str> {
    match value {
        Some(s) if !s.is_empty() => Some(s),
        _ => None,
    }
}

/// `url` without its `https://` or `http://` prefix. Fails the build if
/// `check_url` does, or if the URL ends with `/` (callers append paths that
/// already start with `/`).
const fn strip_scheme(url: &'static str) -> &'static str {
    let rest = check_url(url);
    assert!(
        matches!(rest.as_bytes(), [.., last] if *last != b'/'),
        "network URL must not end with /"
    );
    rest
}

/// `url` without its `https://` or `http://` prefix. Fails the build if the
/// scheme or the host is missing, or if the URL contains whitespace, a control
/// character, `?`, `#`, a quote or a backslash: values are pasted into request
/// paths and into the wallet JavaScript in header.rs.
const fn check_url(url: &'static str) -> &'static str {
    let scheme_len = match url.as_bytes() {
        [b'h', b't', b't', b'p', b's', b':', b'/', b'/', ..] => 8,
        [b'h', b't', b't', b'p', b':', b'/', b'/', ..] => 7,
        _ => panic!("network URL must start with https:// or http://"),
    };
    let rest = url.split_at(scheme_len).1;
    assert!(
        matches!(rest.as_bytes(), [first, ..] if *first != b'/'),
        "network URL must have a host after the scheme"
    );
    let bytes = url.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        assert!(
            bytes[i] > b' ' && !matches!(bytes[i], b'\x7f' | b'?' | b'#' | b'\'' | b'"' | b'\\'),
            "network URL must not contain whitespace, control characters, ?, #, quotes or backslashes"
        );
        i += 1;
    }
    rest
}

/// True for `0x` followed by exactly 40 hex digits.
const fn is_address(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 42 || bytes[0] != b'0' || bytes[1] != b'x' {
        return false;
    }
    let mut i = 2;
    while i < bytes.len() {
        if !bytes[i].is_ascii_hexdigit() {
            return false;
        }
        i += 1;
    }
    true
}

/// Value of a `0x`-prefixed hex string.
const fn hex_value(hex: &str) -> u64 {
    assert!(
        matches!(hex.as_bytes(), [b'0', b'x', _, ..]),
        "chain_id_hex must start with 0x"
    );
    match u64::from_str_radix(hex.split_at(2).1, 16) {
        Ok(value) => value,
        Err(_) => panic!("chain_id_hex is not a hex number"),
    }
}
