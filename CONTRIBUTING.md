# Contribute to Astra

Bug reports, ideas and pull requests are welcome.

## Report a bug

[Open an issue](https://github.com/eimacon-gtb/astra/issues/new/choose) with your system, your Astra version and the steps that cause the bug.

## Send a change

1. For anything large, open an issue first so we can agree on it.
2. Follow [Build, test and release](docs/building.md) to get the app running.
3. Keep each pull request to one change, and run `cargo test --bin Astra`.
4. Say what you tested, and on which system. CI builds and tests Windows and macOS on every pull request.

Code for one system goes in `src/windows/` or `src/macos/`. If both need it, keep the names and arguments the same in each.
