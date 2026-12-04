#!/bin/sh
# Takes the README screenshots on macOS, from the made-up data of demo-data.py in a throwaway
# home folder, so that they show no real history. Aguin comes to the front for each capture.
set -eu
cd "$(dirname "$0")/.."

scripts/bundle-macos.sh
app="$PWD/target/release/Aguin.app"
# The physical path, so that the paths in the data begin with the HOME that Aguin sees.
work=$(cd "$(mktemp -d)" && pwd -P)
trap 'rm -rf "$work"' EXIT
mkdir -p docs/screenshots

# Prints the id of the main window of the process given as its argument.
cat >"$work/window.swift" <<'EOF'
import CoreGraphics
let pid = Int32(CommandLine.arguments[1])!
let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
for window in windows where (window[kCGWindowOwnerPID as String] as? Int32) == pid
    && (window[kCGWindowLayer as String] as? Int) == 0 {
    let bounds = window[kCGWindowBounds as String] as? [String: Double] ?? [:]
    if (bounds["Width"] ?? 0) > 600 { print(window[kCGWindowNumber as String]!) }
}
EOF

idle_seconds() {
	ioreg -c IOHIDSystem | awk '/HIDIdleTime/ { print int($NF / 1000000000); exit }'
}

for scene in history threads search; do
	# A locked screen hides every window, and a hidden window draws nothing.
	if ioreg -n Root -d1 | grep -q '"CGSSessionScreenIsLocked"=Yes'; then
		echo "The screen is locked. Unlock it, then run this script again." >&2
		exit 1
	fi
	python3 scripts/demo-data.py "$work/home" --scene "$scene"
	# Waits for a pause in typing, which would otherwise go to Aguin's search field.
	while [ "$(idle_seconds)" -lt 3 ]; do sleep 1; done
	# open brings the app to the front, which a program started from a shell cannot do.
	open -n --env HOME="$work/home" --env XDG_DATA_HOME --env XDG_CONFIG_HOME \
		--env ATUIN_CONFIG_DIR "$app"
	sleep 4
	pid=$(pgrep -n -f "$app/Contents/MacOS/aguin")
	window=$(swift "$work/window.swift" "$pid" | head -n 1)
	screencapture -x -l "$window" "docs/screenshots/$scene.png"
	# Half the Retina size: still sharp on a README page, at half the bytes.
	sips -Z 1600 "docs/screenshots/$scene.png" >/dev/null
	kill "$pid"
	echo "docs/screenshots/$scene.png"
done
