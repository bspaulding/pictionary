# Pictionary

A multiplayer drawing game with a Rust (actix-web) backend and a Svelte frontend.

## Running locally

The Nix flake provides the Rust and Node toolchains. You need
[Nix](https://nixos.org/download/) with flakes enabled.

From the repository root, enter the dev shell:

```sh
nix develop
```

Then, inside that shell, build the frontend and start the server:

```sh
cd frontend
npm ci
npm run build

cd ../backend
cargo run
```

Open <http://localhost:3000>.

The backend serves the built frontend from `../frontend/dist`, so run
`cargo run` from the `backend/` directory.

To use a different port, set `PORT`:

```sh
PORT=8080 cargo run
```

## Developing

To rebuild the frontend on every change, run this in a second `nix develop` shell
while the server is running, then refresh the browser:

```sh
cd frontend
npm run build -- --watch
```

Restart `cargo run` after changing backend code.

`npm run dev` is not enough to play the game: the frontend opens its WebSocket
on the same host that served the page, and the Vite dev server has no proxy to
the backend.

## Tests

Inside the dev shell:

```sh
cd backend
cargo test
```
