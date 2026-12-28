#!/bin/sh
# Test the Capsicum sandbox of a staged glycin build without installing it.
#
# usage: run.sh WRKSRC STAGEDIR [TEST_TARGET_DIR]
#
# TEST_TARGET_DIR is a cargo target directory with glycin's own test suite and
# test loader, see build-tests.sh. Without it, only the first half is run.
set -eu

here=$(dirname "$(realpath "$0")")
wrksrc=$(realpath "$1")
prefix=$(realpath "$2")/usr/local
target=${3:+$(realpath "$3")/release}
python=${PYTHON:-python3}
images=$wrksrc/tests/test-images/images
tmp=$(realpath "$(mktemp -d -t glycin-sandbox)")
trap 'rm -rf "$tmp"' EXIT
failed=""

step() {
	name=$1
	shift
	echo "=== $name"
	"$@" || failed="$failed
  $name"
}

# Cargo puts its output in "deps", or since 1.100 in "build/CRATE/HASH/out"
# usage: outputs RELEASE_DIR NAME_PATTERN
outputs() {
	for dir in "$1/deps" "$1/build"; do
		[ ! -d "$dir" ] || find "$dir" -type f -name "$2" -print0
	done | xargs -0 ls -t
}

# usage: library RELEASE_DIR CRATE
library() {
	found=$(outputs "$1" "lib$2-*.rlib" | head -n 1)
	[ -n "$found" ] || { echo "No library of $2 in $1" >&2; return 1; }
	echo "$found"
}

# usage: search_path RELEASE_DIR
search_path() { outputs "$1" "lib*" | sed 's,/[^/]*$,,' | sort -u | sed 's,^,-L dependency=,'; }

# Loader configs contain absolute paths. Without this, the installed loaders
# would be tested instead of the staged ones.
loaders="$tmp/data/glycin-loaders/2+/conf.d"
mkdir -p "$loaders" "$tmp/probe-data/glycin-loaders/2+/conf.d"
for conf in "$prefix"/share/glycin-loaders/2+/conf.d/*.conf; do
	sed "s,^Exec=/usr/local,Exec=$prefix," "$conf" > "$loaders/${conf##*/}"
done

export LD_LIBRARY_PATH="$prefix/lib" GI_TYPELIB_PATH="$prefix/lib/girepository-1.0"
export GSETTINGS_BACKEND=memory GLYCIN_DATA_DIR="$tmp/data"

# Everything below uses exactly the modules that are built into the loaders
cp "$here"/*.rs "$wrksrc"/cargo-crates/glycin-utils-*/src/capsicum.rs \
	"$wrksrc/glycin-loaders/glycin-svg/src/freebsd.rs" "$tmp/"

libc=$(library "$wrksrc/_build/cargo-target/release" libc)
rustc --edition 2024 -C panic=abort -A warnings --extern "libc=$libc" \
	-o "$tmp/probe" "$tmp/probe.rs"
mkfifo "$tmp/probe.fifo"
printf '[loader:image/png]\nExec=%s\nIdentifiers=0:\\\\x89PNG;\nExtension=png\n' "$tmp/probe" \
	> "$tmp/probe-data/glycin-loaders/2+/conf.d/probe.conf"

# usage: probe MODE [VARIABLE=VALUE]...
probe() {
	mode=$1
	shift
	env GLYCIN_DATA_DIR="$tmp/probe-data" "$@" \
		"$python" "$here/run.py" "$mode" "$images/color.png" "$tmp/probe.fifo"
}

# No descriptor 99 exists, so the sandbox can't be set up
fail_closed() {
	result=0
	for loader in "$prefix"/libexec/glycin-loaders/2+/*; do
		code=0
		# Has to be a pipe: loaders are killed when they write to a regular file
		output=$("$loader" --dbus-fd 99 2>&1 </dev/null) || code=$?
		case "$code $output" in
		"3 "*"Refusing to run without sandbox"*)
			echo "ok      ${loader##*/}" ;;
		*)
			echo "FAILED  ${loader##*/}: exit code $code, $output"
			result=1 ;;
		esac
	done
	return $result
}

# A loader that works, but does not confine itself, must not get any image
unconfined() {
	conf="$tmp/unconfined/glycin-loaders/2+/conf.d"
	mkdir -p "$conf"
	printf '#!/bin/sh\nexec "%s" "$@" --no-sandbox\n' \
		"$prefix/libexec/glycin-loaders/2+/glycin-image-rs" > "$tmp/unconfined/loader"
	chmod +x "$tmp/unconfined/loader"
	sed "s,^Exec=.*,Exec=$tmp/unconfined/loader," "$loaders/glycin-image-rs.conf" \
		> "$conf/glycin-image-rs.conf"
	output=$(env GLYCIN_DATA_DIR="$tmp/unconfined" "$python" "$here/live.py" \
		"$prefix/libexec/" "$images/color.png" 2>&1) || true
	case "$output" in
	*"color.png: "*"did not enter the sandbox"*)
		echo "ok      rejected by libglycin" ;;
	*)
		echo "FAILED  $output"
		return 1 ;;
	esac
}

step "escape attempts" probe sandbox
step "broken descriptor, has to fail closed" probe refuse RUST_LOG=probe-bad-fd
step "control: same attempts without sandbox" probe control GLYCIN_DISABLE_SANDBOX=i-know-the-risks
step "all loaders fail closed" fail_closed
step "unconfined loaders are rejected" unconfined
step "state of live loader processes" "$python" "$here/live.py" "$prefix/libexec/" "$images"/color/* "$images"/fonts/*
step "C API" "$python" "$wrksrc/tests/libglycin.py"
step "text and size of SVG" "$python" "$here/svg.py" "$images"

thumbnails() {
	result=0
	for image in color/color.png color/color.jpg color/color.svg color/color.avif color/color.jxl; do
		out="$tmp/thumbnail.png"
		rm -f "$out"
		"$prefix/bin/glycin-thumbnailer" --input "file://$images/$image" --output "$out" --size 128 || true
		if file "$out" | grep -q 'PNG image data, 128 x 85'; then
			echo "ok      $image"
		else
			echo "FAILED  $image"
			result=1
		fi
	done
	return $result
}
step "thumbnails" thumbnails

# Nothing else confines thumbnailers on FreeBSD, so the loaders have to do it.
# Uses the loader that does not confine itself from above.
unconfined_thumbnail() {
	out="$tmp/unconfined.png"
	output=$(env GLYCIN_DATA_DIR="$tmp/unconfined" "$prefix/bin/glycin-thumbnailer" \
		--input "file://$images/color.png" --output "$out" --size 128 2>&1) || true
	case "$output" in
	*"did not enter the sandbox"*)
		echo "ok      rejected by glycin-thumbnailer" ;;
	*)
		echo "FAILED  thumbnail without sandbox: $output"
		return 1 ;;
	esac
	[ ! -e "$out" ] || { echo "FAILED  thumbnail was written"; return 1; }
}
step "thumbnails are not made without sandbox" unconfined_thumbnail

if [ -n "$target" ]; then
	# usage: build NAME CRATE...
	build() {
		name=$1
		shift
		externs=""
		for crate; do
			library=$(library "$target" "$crate")
			externs="$externs --extern $crate=$library"
		done
		# The libraries only contain bitcode, hence the LTO
		rustc --edition 2024 -C panic=abort -C lto -A warnings $(search_path "$target") \
			-L native=/usr/local/lib $externs -o "$tmp/$name" "$tmp/$name.rs"
	}

	exposed() {
		mkdir -p "$tmp/exposed/base"
		echo content > "$tmp/exposed/base/file"
		echo secret > "$tmp/exposed/outside"
		# Has to be a pipe, since nothing can be written to regular files
		code=0
		output=$("$tmp/exposed-dirs" --ro-dir "$tmp/exposed/base" 2>&1 3<>/dev/null) || code=$?
		echo "$output"
		return $code
	}

	linked() {
		mkdir "$tmp/linked"
		"$tmp/linked-files" "$images/color.png" "$tmp/linked"
	}

	upstream() {
		result=0
		# The suite uses busctl from systemd to print the D-Bus interface
		mkdir "$tmp/bin"
		cat > "$tmp/bin/busctl" <<-'BUSCTL'
		#!/bin/sh
		# busctl introspect --user --xml-interface SERVICE OBJECT
		exec gdbus introspect --session --xml --dest "$4" --object-path "$5"
		BUSCTL
		chmod +x "$tmp/bin/busctl"
		sed "s,^Exec *=.*,Exec=$target/glycin-test," "$wrksrc"/glycin-loaders/glycin-test/*.conf \
			> "$loaders/glycin-test.conf"
		for test in change_memory_format dbus_api_stability glycin_test \
		    processor_creator processor_editor processor_loader; do
			# The suite is statically linked, and has to be started from its directory
			# The test loader has the same name as a test, but does not know --list
			for binary in $(outputs "$target" "$test-*" | grep -v '\.d$'); do
				"$binary" --list > "$tmp/$test.list" 2>/dev/null </dev/null && break
			done
			if (cd "$wrksrc/tests" && PATH="$tmp/bin:$PATH" \
			    timeout 600 dbus-run-session -- "$binary") > "$tmp/$test.log" 2>&1; then
				echo "ok      $test: $(sed -n 's/^test result: ok. \([0-9]* passed\).*/\1/p' "$tmp/$test.log")"
			else
				echo "FAILED  $test"
				grep '^test .*FAILED$' "$tmp/$test.log" | sort -u
				[ -z "${LOG_DIR:-}" ] || cp "$tmp/$test.log" "$LOG_DIR/"
				result=1
			fi
		done
		return $result
	}

	build exposed-dirs glycin_utils gio
	build linked-files glycin_core gdk4 async_io
	step "exposed directories are read-only" exposed
	step "files linked in SVG" linked
	step "test suite of glycin" upstream
fi

if [ -n "$failed" ]; then
	echo "FAILED:$failed"
	exit 1
fi
echo "All steps passed"
