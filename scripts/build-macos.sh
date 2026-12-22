#!/bin/bash
# Local ad-hoc signed app. Does not submit anything to Apple.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -s)" == Darwin ]] || { echo '请在 macOS 上运行本脚本' >&2; exit 1; }
arch="$(uname -m)"
export MACOSX_DEPLOYMENT_TARGET=13.0
export CARGO_TARGET_DIR="$PWD/target"
cargo build --release --workspace --locked
python3 scripts/components.py target/release "darwin-$arch"
mkdir -p dist
stage="$(mktemp -d "$PWD/target/Voxwing.XXXXXXXX")"
trap 'rm -rf "$stage"' EXIT
app="$stage/Voxwing.app"
bin="$app/Contents/MacOS"
res="$app/Contents/Resources"
mkdir -p "$bin" "$res/models/zh" "$stage/mark.iconset"
cp target/release/{voxwing,voxwing-voice,libonnxruntime.dylib} "$bin/"
cp target/release/models/zh/{tokens.txt,model.int8.onnx} "$res/models/zh/"
mkdir -p "$res/models/en"
cp target/release/models/en/{tokens.txt,{encoder,decoder,joiner}-epoch-99-avg-1-chunk-16-left-128.int8.onnx} "$res/models/en/"
cp -R licenses docs README.md README.zh-CN.md NOTICE.md target/release/onnxruntime-* "$res/"
icon="$(find target/release/build -name Voxwing.png -print | head -n 1)"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$icon" --out "$stage/mark.iconset/icon_${size}x${size}.png" > /dev/null
    sips -z "$((size*2))" "$((size*2))" "$icon" --out "$stage/mark.iconset/icon_${size}x${size}@2x.png" > /dev/null
done
iconutil -c icns "$stage/mark.iconset" -o "$res/Voxwing.icns"
cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleDevelopmentRegion</key><string>zh_CN</string>
<key>CFBundleIdentifier</key><string>app.voxwing.desktop</string>
<key>CFBundleExecutable</key><string>voxwing</string>
<key>CFBundleName</key><string>Voxwing</string>
<key>CFBundleDisplayName</key><string>声羽 Voxwing</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>Voxwing</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundleShortVersionString</key><string>0.4.0</string>
<key>LSMinimumSystemVersion</key><string>13.0</string>
<key>LSUIElement</key><true/>
<key>NSHighResolutionCapable</key><true/>
<key>NSMicrophoneUsageDescription</key><string>声羽在你启动录音后使用本地模型将语音转换为文字。</string>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$bin/libonnxruntime.dylib"
codesign --force --sign - "$bin/voxwing-voice"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
out="$PWD/dist/Voxwing-0.4.0-macos-$arch.zip"
ditto -c -k --keepParent "$app" "$out"
shasum -a 256 "$out"
