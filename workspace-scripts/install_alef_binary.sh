#!/usr/bin/env bash
# Install the reviewed Linux x86_64 Alef release binary without compiling it.
set -euo pipefail

version_file="${1:-workspace-scripts/alef-version}"
install_dir="${2:?usage: install_alef_binary.sh VERSION_FILE INSTALL_DIR}"
alef_version="$(tr -d '[:space:]' < "$version_file")"

if [[ "$(uname -s)" != Linux || "$(uname -m)" != x86_64 ]]; then
  printf 'Alef binary installer only supports Linux x86_64 (got %s/%s)\n' "$(uname -s)" "$(uname -m)" >&2
  exit 1
fi

case "$alef_version" in
  1.2.0)
    alef_sha256=cf7fe363681db1132eed6044099d5cc48876b960906c342c6bdb80f40c3a0549
    ;;
  1.1.0)
    alef_sha256=8d6e8c7f6363ada2520a060a5ad03391a7c36180c868dc400366b6dde8914b2c
    ;;
  1.0.3)
    alef_sha256=581d85a8776a517ac14c539f23aa91b64b24fd789a13a936bd1c24d7f3034609
    ;;
  1.0.2)
    alef_sha256=3f11e0d44eff821e67368f62a43681cc53b90c3092ea61b13e43dfec34a075b0
    ;;
  1.0.1)
    alef_sha256=40659dc371d37ae6cbfb312efe7e79a4f9068245cafca212f76f5bf74aec228d
    ;;
  1.0.0)
    alef_sha256=a34c2881907d87c7cdb2662de8f3329a0778813851bc0db6d1d7888b2952a5aa
    ;;
  0.135.14)
    alef_sha256=8f2ccf17de17550f451dfe5bc2a9b156766476f8af415a75a3ceaeb53308c065
    ;;
  0.135.12)
    alef_sha256=3ad64e9ba4a514c35a2a1eaae88676f0def43c364aa7aa812830d63be145f9a5
    ;;
  0.135.4)
    alef_sha256=cce8c1eb9a831b215281890900ea39db0e9511b90dd784463deaad0b281d677a
    ;;
  0.134.17)
    alef_sha256=08a34425a871ca5003fd69dc64db0c708da5da18e64b9e22c7e0dd7d1c549b28
    ;;
  0.132.8)
    alef_sha256=167c2ebafaa5e886bf630f5085245a50585fef1df95262a158b7fb2c837118eb
    ;;
  0.132.7)
    alef_sha256=be5ee5fc282c54cfa5ea34f24428e36ae213b153b3f3a74ab74154e24d4897d9
    ;;
  0.132.6)
    alef_sha256=b3f11704dafe1fe2223a4886f8e0d16f45914faba15474fac8f91012aadad9c9
    ;;
  0.132.0)
    alef_sha256=9e13d30698897126147e274d735a67e8afeaee2982b87c56614bf7637b4312a3
    ;;
  0.131.0)
    alef_sha256=181611cba41156e53bdcca5997e9b517189078f98b0371aab644aab5e35b0f18
    ;;
  0.129.0)
    alef_sha256=3217622be4265c524e512d63b522115e7852ca0bfbe29f95bbdfdc2a287fbce8
    ;;
  0.128.0)
    alef_sha256=696400c3737881868ffd96e0f44beac4bdbbecd0e5fa8539e1cb1fd22e9bf365
    ;;
  *)
    printf 'No reviewed Linux binary checksum for Alef %s\n' "$alef_version" >&2
    exit 1
    ;;
esac

download_dir="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/alef-${alef_version}-linux-x86_64"
archive="$download_dir/alef-x86_64-unknown-linux-gnu.tar.gz"
mkdir -p "$download_dir" "$install_dir"
curl --fail --location --silent --show-error \
  "https://github.com/xberg-io/alef/releases/download/v${alef_version}/alef-x86_64-unknown-linux-gnu.tar.gz" \
  --output "$archive"
printf '%s  %s\n' "$alef_sha256" "$archive" | sha256sum --check
tar -xzf "$archive" -C "$download_dir"
install -m 0755 "$download_dir/alef-x86_64-unknown-linux-gnu/alef" "$install_dir/alef"

installed_version="$("$install_dir/alef" --version | sed -n 's/^alef //p')"
if [[ "$installed_version" != "$alef_version" ]]; then
  printf 'Expected Alef %s, installed %s\n' "$alef_version" "$installed_version" >&2
  exit 1
fi
