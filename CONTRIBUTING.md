# Contributing

Anyone can propose changes. You don't need any permissions on this repository.

## Pull request step by step

1. **Fork** the repository (the *Fork* button on GitHub).
2. Clone your fork and create a branch for your change, e.g. `git switch -c my-change`.
3. Make the change:
   - **The mod**, in `mods/vaalforged-tracker/`, follows the
     [LocalExile-Mods rules](https://github.com/LocalExile/LocalExile-Mods/blob/main/AGENTS.md): no committed binaries or
     scripts, no Harmony/IL patching, private reflection or raw memory access, data only in `data/mods/<id>/`, and a clean
     `/mod_reload` and `/mod_disable`. Bump `version` in `mod.json`, update `CHANGELOG.md`, and update the entry in
     `mods.json` to match (Waypoint's Browse panel reads it).
   - **The program**, in `app/`, never reads the game's memory and never touches its process. Update `app/CHANGELOG.md`.
   - Never commit pictures, fonts or other files from the game.
4. Push the branch to your fork and open a **pull request to `main`**, with a Conventional Commit title such as
   `feat(vaalforged-tracker): ...` or `fix(vaalforged-tracker): ...`.

## What happens to your PR

- CI (the `build` workflow) checks `mods.json`, builds the mod against LocalExile 0.9.1-beta, and tests the mod and the
  program. A PR can only be merged once this check passes.
- The repository owner reviews the changes and decides whether to merge.
- One change per PR and a short "what and why" description make reviewing much easier.

## License

By submitting a PR, you agree that your contribution is licensed under [MIT](LICENSE), like the rest of the project.
