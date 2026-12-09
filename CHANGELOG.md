# Unreleased

## AeroCloud

### Features

  - Add support for AeroCloud v8 under `nf aerocloud v8`, operating within organisations like `v7` (`--org`, `--personal`, `set-org`):
    - `create-project` creates a project with a `--profile` (cycling, automotive or generic) and a `--mode`. Projects in comparison mode take the settings their simulations share with `--comparison-settings`.
    - `delete-projects` deletes projects without simulations.
    - `list-projects` lists projects, with their profile and mode.
    - `list-simulations` lists the simulations of a project, filtering by status, quality, fluid speed, yaw, pitch and metadata. `--show-results` shows results for each fluid direction, with forces and moments along the wind or, with `--frame model`, along the model axes.
    - `list-files` lists uploaded files, filtering by status and whether simulations use them.
    - `delete-files` deletes files no simulation uses.
    - `create-file` uploads a file in parallel parts, then waits for its parts to be found and shows their ids.
    - `create-simulation` creates a simulation in an exploration or comparison project. `--draft` creates a draft, without charging credits.
    - `submit-simulations` submits drafts, charging their credits and starting them.
    - `delete-simulations` deletes simulations.
    - `wait-for-simulations` waits for simulations to complete.
    - `batch` reviews and submits many simulations at once from a folder, like `v7 batch`. Each folder's `params.json` takes the params of `create-simulation` for the mode of the project picked, and parts are set up by name next to each file. `ctrl+d` creates drafts instead of submitting.

### Fixes

  - `v7 batch` shows the rotation of a reusable model's files, instead of showing `none` for rotated files and the identity for files without rotation.
  - `v7 batch` fails with an error instead of crashing without a terminal, and refuses to start when its output is redirected, instead of drawing its UI into a file or a pipe.

# 1.9.0 - 2026-11-05

## General

  - Tables no longer squeeze every column down to a single character when the terminal reports no width, e.g. under `docker run -t` or in Nix builds.

## AeroCloud

### Features

  - Add support for organisations:
    - `org list` lists the organisations you are a member of. Pass `--members` to also show their members.
    - `v7` commands operate within an organisation with `--org <ORG_ID>` (or `NF_AEROCLOUD_ORG`). `v7 list-reusable-models` is not available within organisations.
    - `set-org <ORG_ID>` saves a default organisation for `v7` commands, `unset-org` removes it. `nf config show` displays it.
    - `--personal` operates within your personal workspace, ignoring `--org` and the default organisation.
    - `v7 batch` shows the organisation, or your personal workspace, in its headers.
    - Other `v7` commands print the workspace they operate within on stderr before running, unless `--json` is set.

### Improvements

  - API errors are shown as a short message, e.g. `API responded with 403 Forbidden: …`, instead of a dump of the whole response. Errors about specific attributes are still shown as a table.
  - Invalid or expired tokens are reported as `401 Unauthorized`, with a suggestion on how to replace the token depending on where it came from: `--aerocloud-auth-token`, `NF_AEROCLOUD_AUTH_TOKEN` or the config file.
  - Temporary errors from the authentication gateway (e.g. `503 Service Unavailable`) are retried like other temporary failures.

# 1.8.0 - 2026-09-30

## General

  - Log files written via `--log-to-path` no longer contain ANSI color codes.

## AeroCloud

### Breaking changes

  - `--file-upload-concurrency` now only applies to small files (default raised from 1 to 8). Large files are controlled by the new `--large-file-upload-concurrency` (default 1), and `--large-file-threshold` (default 64MiB) decides which is which. Previously neither this flag nor `--api-request-concurrency` actually limited concurrent requests.
  - `--api-request-concurrency` now only applies to creating models and simulations (default raised from 8 to 16). Finalising models is not limited.
  - `v7 create-model` now fails when a part named in the params is not found in the uploaded file, like `v7 batch` does, instead of only logging a warning.

### Improvements

  - Retry failed uploads and API requests with exponential backoff. Every upload attempt fetches a fresh upload url, so queued uploads no longer fail on expired urls.
  - Finalising a model has its own 15 minute HTTP timeout.
  - Read files in 1MiB chunks when uploading.
  - `v7 create-model` and `v7 batch`: small files upload in parallel, large ones sequentially. Each model is finalised as soon as its own files are uploaded, in parallel with other uploads, and its simulation is created right after.
  - `v7 batch`:
    - Logs no longer get written over the UI when `--log-to-path` is not set.
    - Upload progress stays accurate across retries and failed simulations, and no longer slows uploads down.
    - Improve readability of text inside progress bars.
    - Press `l` to show logs in a scrollable view that follows new lines as they come in. Logs are also written to a temporary file (unless `--log-to-path` is set), whose path is printed on exit.
    - Pan the simulation detail pane horizontally with `←/→` when it has focus. Its key bindings are now shown at the bottom of the pane while focused.
    - The simulations list now has a scrollbar and can be panned horizontally with `←/→` when it has focus. Its key bindings are now shown at the bottom of the list while focused.

# 1.7.0 - 2026-09-23

## General

  - Sign Windows `.exe`s via Azure Artifact Signing.
  - Temporarily drop native support for Windows ARM (`aarch64-pc-windows-msvc`), as `cargo-dist` is not able to sign them. Will be put back once it does.

## AeroCloud

### Features

  - Add support for `has_tyre_plinth` to v7 simulations

# 1.6.0 - 2026-09-02

## AeroCloud

### Features

  - Add support for `symmetry` to v7 simulations [#174](https://github.com/nablaflow/cli/pull/174)

# 1.5.0 - 2026-08-07

## AeroCloud

### Breaking changes

  - Removed flags:
      - `--http-timeout-secs`, see below.

### Features

  - Add support for enabling `assistant` to v7 simulations.

### Improvements

  - In `batch`, sort simulation names lexicographically.
  - Concurrency limits on HTTP requests to avoid rate-limits.
    New flags:
      - `--api-http-timeout-secs`
      - `--file-upload-http-timeout-secs`
      - `--file-upload-concurrency`
      - `--api-request-concurrency`
    Removed flags:
      - `--http-timeout-secs`

### Chores

  - Bump rustc to 1.97.1
  - Bump flake inputs
  - Bump rust deps

# 1.4.0 - 2026-07-14

## AeroCloud

### Features

  - Add support for `flow_monitor` to v7 simulations [#167](https://github.com/nablaflow/cli/pull/167)

# 1.3.0 - 2026-06-04

## AeroCloud

### Features

  - Add support for `ceiling` to v7 simulations [#160](https://github.com/nablaflow/cli/pull/160)

# 1.2.0 - 2026-03-02

## AeroCloud

### Features

  - Add `v7 list-reusable-models` command. [#146](https://github.com/nablaflow/cli/pull/146)
  - Add support for reusable models in `v7 batch`. [#147](https://github.com/nablaflow/cli/pull/147)

# 1.1.0 - 2026-01-28

## AeroCloud

### Features

  - Add `boundary_layer_treatment` field to v7 simulations [#138](https://github.com/nablaflow/cli/pull/138)

### Improvements

  - Use text in place of emojis for simulation statuses.
  - Improve formatting of boundary layer treatment.


# 1.0.0 - 2026-01-19

### Features

  - Check for latest CLI version. This check can be disabled and won't be performed in any case when running with `--json`.


# 1.0.0-rc.2 - 2026-01-10

## AeroCloud

### Improvements

  - Optimise for large file uploads. [#135](https://github.com/nablaflow/cli/pull/135)


# 1.0.0-rc.1 - 2026-01-05

## AeroCloud

### Features

#### v7

  - In the interactive UI, add the ability to reload sims from disk using `r`.


# 1.0.0-beta.1 - 2025-12-30

Initial testing release with AeroCloud support.

## AeroCloud

### Features

#### v7

  - List/create/delete projects.
  - Create models for simulations.
  - List/create/delete simulations.
  - Various utils to integrate the CLI in scripting envs.
  - An interactive UI for submitting a batch of simulations.

#### v6 (end of life, read-only):

  - List/create/delete projects.
  - List/delete simulations.
