#!/bin/sh
# Build the shared Rust core for Android and place the JNI libraries where
# Gradle can package them. Requires the Android NDK and Rust's Android targets
# (rustup target add aarch64-linux-android x86_64-linux-android).
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
workspace=$(cd "$root/.." && pwd)
api=${FLOWLIST_ANDROID_API:-26}

sdk_dir="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
if [ -z "$sdk_dir" ] && [ -f "$root/local.properties" ]; then
	sdk_dir=$(sed -n 's/^sdk\.dir=//p' "$root/local.properties" | head -n 1)
fi
if [ -z "$sdk_dir" ]; then
	sdk_dir="$HOME/Library/Android/sdk"
fi

ndk="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
if [ -z "$ndk" ]; then
	ndk=$(find "$sdk_dir/ndk" -maxdepth 1 -mindepth 1 -type d 2>/dev/null | sort -V | tail -n 1)
fi
if [ -z "$ndk" ] || [ ! -d "$ndk/toolchains/llvm/prebuilt" ]; then
	echo "error: Android NDK not found. Install it with sdkmanager 'ndk;28.2.13676358'." >&2
	exit 1
fi

host=$(cd "$ndk/toolchains/llvm/prebuilt" && ls -1 | head -n 1)
toolchain="$ndk/toolchains/llvm/prebuilt/$host/bin"
if [ ! -d "$toolchain" ]; then
	echo "error: NDK toolchain missing at $toolchain" >&2
	exit 1
fi

# Prefer rustup's cargo when present so the installed Android targets are used.
if [ -x "$HOME/.cargo/bin/cargo" ]; then
	PATH="$HOME/.cargo/bin:$PATH"
	export PATH
fi

build_one() {
	triple=$1
	abi=$2
	linker="$toolchain/${triple}${api}-clang"
	if [ ! -x "$linker" ]; then
		echo "error: missing linker $linker" >&2
		exit 1
	fi
	upper=$(printf '%s' "$triple" | tr '-' '_' | tr 'a-z' 'A-Z')
	lower=$(printf '%s' "$triple" | tr '-' '_')
	export "CARGO_TARGET_${upper}_LINKER=$linker"
	export "CC_${lower}=$linker"
	export "AR_${lower}=$toolchain/llvm-ar"
	export "RANLIB_${lower}=$toolchain/llvm-ranlib"
	echo "building flowlist-core for $triple ($abi)"
	(cd "$workspace" && cargo build --locked --release -p flowlist-android --target "$triple")
	mkdir -p "$root/app/src/main/jniLibs/$abi"
	cp "$workspace/target/$triple/release/libflowlist_android.so" \
		"$root/app/src/main/jniLibs/$abi/libflowlist_core.so"
}

build_one aarch64-linux-android arm64-v8a
build_one x86_64-linux-android x86_64
