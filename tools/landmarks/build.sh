#!/bin/sh
# build.sh <name> [preview [folder]] | all: exports examples/look/models/<name>.glb headless; preview renders its turntable into folder.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
blender=${BLENDER:-blender}
log=$(mktemp -t landmarks)
trap 'rm -f "$log"' EXIT

run() {
    if "$blender" -b --factory-startup --python-exit-code 1 "$@" >"$log" 2>&1; then
        grep -E '^(kit|preview):' "$log" || true
    else
        tail -n 25 "$log" >&2
        return 1
    fi
}

build() {
    rm -f "$here/../../examples/look/models/$1.glb"
    run --python-expr "import sys, runpy; sys.path.insert(0, '$here'); runpy.run_path('$here/$1.py', run_name='__main__')"
}

case "${1:-}" in
"" | kit | preview | bosco_verticale)
    echo "usage: build.sh <name> [preview [folder]] | all" >&2
    exit 2
    ;;
all)
    for script in "$here"/*.py; do
        name=$(basename "$script" .py)
        case "$name" in kit | preview | bosco_verticale) continue ;; esac
        echo "== $name"
        build "$name"
    done
    ;;
*)
    test -f "$here/$1.py" || { echo "no $here/$1.py" >&2; exit 2; }
    build "$1"
    if [ "${2:-}" = preview ]; then
        run --python "$here/preview.py" -- "$1" ${3:+"$3"}
    fi
    ;;
esac
