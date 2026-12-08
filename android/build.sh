#!/usr/bin/env bash
set -euo pipefail
umask 077

cd -- "$(dirname -- "$0")/.."
project="$PWD"
sdk="${ANDROID_SDK_ROOT:-${ANDROID_HOME:-}}"
ndk="${ANDROID_NDK_HOME:-$sdk/ndk/27.3.13750724}"
tools="${ANDROID_BUILD_TOOLS:-$sdk/build-tools/35.0.0}"
platform="${ANDROID_PLATFORM_JAR:-$sdk/platforms/android-35/android.jar}"
llvm="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
target_dir="${CARGO_TARGET_DIR:-$project/target}"
[[ "$target_dir" = /* ]] || target_dir="$project/$target_dir"

for required in "$platform" "$tools/aapt2" "$tools/d8" "$tools/zipalign" "$tools/apksigner" "$llvm/aarch64-linux-android24-clang"; do
    if [[ ! -f "$required" ]]; then
        printf 'Falta una herramienta del SDK de Android: %s\n' "$required" >&2
        exit 1
    fi
done

metadata="$(cargo metadata --format-version 1 --locked)"
miniquad="$(python3 -c 'import json, pathlib, sys; print(pathlib.Path(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"] == "miniquad")).parent)' <<< "$metadata")"
version="$(python3 -c 'import json, sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "luz-de-avalon"))' <<< "$metadata")"
version_code="$(awk -F. '{ print $1 * 1000000 + $2 * 1000 + $3 }' <<< "$version")"
mkdir -p "$target_dir"
stage="$(mktemp -d "$target_dir/.android-build.XXXXXX")"
trap 'rm -rf -- "$stage"' EXIT
mkdir -p "$stage/java" "$stage/classes" "$stage/payload/assets"

python3 - "$miniquad" "$stage/java" <<'PY'
from pathlib import Path
import sys

source, dest = map(Path, sys.argv[1:])
activity = (source / "java" / "MainActivity.java").read_text()
activity = activity.replace("TARGET_PACKAGE_NAME", "org.luzdeavalon.game")
activity = activity.replace("LIBRARY_NAME", "luz_de_avalon")
activity = activity.replace("view = new QuadSurface(this);",
                            "setFullScreen(true);\n        view = new QuadSurface(this);", 1)
activity = activity.replace(
    "public InputConnection onCreateInputConnection(EditorInfo outAttrs)",
    "public boolean onCheckIsTextEditor() { return true; }\n\n"
    "    @Override\n    public InputConnection onCreateInputConnection(EditorInfo outAttrs)",
    1,
)
activity = activity.replace("super.onCreateInputConnection(outAttrs)", "new AvalonInput(this, outAttrs)", 1)
(dest / "MainActivity.java").write_text(activity)
(dest / "QuadNative.java").write_bytes((source / "java" / "QuadNative.java").read_bytes())
PY

sources=("$stage"/java/*.java android/AvalonActivity.java android/AvalonInput.java)
if command -v javac >/dev/null; then
    javac -encoding UTF-8 -source 8 -target 8 -bootclasspath "$platform" -d "$stage/classes" "${sources[@]}"
else
    : "${ECJ_JAR:?Instala un JDK con javac o indica ECJ_JAR}"
    java -jar "$ECJ_JAR" -nowarn -encoding UTF-8 -proc:none -source 8 -target 8 -bootclasspath "$platform" \
        -d "$stage/classes" "${sources[@]}"
fi
(cd "$stage/classes" && zip -qr "$stage/avalon.jar" .)
"$tools/d8" --lib "$platform" --min-api 24 --release --output "$stage/payload" "$stage/avalon.jar"

export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$llvm/aarch64-linux-android24-clang"
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$llvm/x86_64-linux-android24-clang"
export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C link-arg=-Wl,-z,max-page-size=16384"
for arch in arm64-v8a x86_64; do
    target=aarch64-linux-android
    if [[ "$arch" = x86_64 ]]; then
        target=x86_64-linux-android
    fi
    cargo rustc --locked --release --lib --crate-type cdylib --target "$target" --target-dir "$target_dir"
    mkdir -p "$stage/payload/lib/$arch"
    "$llvm/llvm-strip" --strip-unneeded "$target_dir/$target/release/libluz_de_avalon.so" \
        -o "$stage/payload/lib/$arch/libluz_de_avalon.so"
done

cp LICENSE assets/dejavu-license.txt "$stage/payload/assets/"
for license in "$miniquad"/LICENSE*; do
    if [[ -f "$license" ]]; then
        cp "$license" "$stage/payload/assets/miniquad-$(basename "$license")"
    fi
done
"$tools/aapt2" link -I "$platform" --manifest android/AndroidManifest.xml \
    --version-code "$version_code" --version-name "$version" -o "$stage/unsigned.apk"
(cd "$stage/payload" && zip -q0r "$stage/unsigned.apk" classes.dex lib assets)
"$tools/zipalign" -P 16 -f 4 "$stage/unsigned.apk" "$stage/aligned.apk"

key_dir="${ANDROID_USER_HOME:-${XDG_DATA_HOME:-$HOME/.local/share}/luz-de-avalon}"
keystore="${AVALON_KEYSTORE:-$key_dir/avalon-release.p12}"
pass_file="${AVALON_KEY_PASSWORD_FILE:-$key_dir/avalon-release.pass}"
if [[ ! -e "$keystore" && ! -e "$pass_file" ]]; then
    mkdir -p "$(dirname "$keystore")" "$(dirname "$pass_file")"
    openssl rand -hex 24 > "$pass_file"
    keytool -genkeypair -keystore "$keystore" -storetype PKCS12 \
        -storepass:file "$pass_file" -alias avalon -keyalg RSA -keysize 2048 -validity 10000 \
        -dname 'CN=La Luz de Avalon'
fi
output="$target_dir/La-luz-de-Avalon-$version-Android.apk"
"$tools/apksigner" sign --v4-signing-enabled false --ks "$keystore" --ks-pass "file:$pass_file" --ks-key-alias avalon --out "$stage/signed.apk" "$stage/aligned.apk"
"$tools/apksigner" verify "$stage/signed.apk"
"$tools/zipalign" -c -P 16 4 "$stage/signed.apk"
mv -f -- "$stage/signed.apk" "$output"
printf '%s\n' "$output"
