# xmip-core-contract-toml

TOML (Tom's Obvious, Minimal Language) content contract: well-formed always, holding the keys and types a layout names when a Location binds one. A technology of [xmip-core-contract](https://github.com/xmip-io/xmip-core-contract).

A Stream that is not TOML fails naming its line and column. The layout is a
small TOML document, `src/layout.rs`: a required key per leaf, its type as
the value, nested by dotted path. The YAML (YAML Ain't Markup Language)
contract reads the same layout.

## The declaration

`src/declaration.rs`: `SETTINGS`, `reference`, the path of the layout
documents are held to, and `NAME`, `toml`, the word a Validate step's
`format` names it by ([Adding a
contract](../doc/adding-a-contract.md#the-declaration)).

## Verification

The included workflow is manual-only and calls the versioned shared workflow at
`xmip-io/.github@v1`.
