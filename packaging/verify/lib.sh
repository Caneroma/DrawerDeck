# Shared helpers for the in-container verification runners (POSIX sh).
# Sourced by run-in-container.sh and run-wine-in-container.sh. Not executed directly.

SAFE_PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

# result ARTIFACT STATUS REASON: one machine-readable line for the host script.
result() {
    printf 'RESULT|%s|%s|%s\n' "$1" "$2" "$(printf '%s' "$3" | tr '\n|' '  ')"
}

log() {
    printf 'LOG|%s\n' "$*"
}

alive() {
    kill -0 "$1" 2>/dev/null
}

# port_listening PORT: succeeds when a TCP socket is in LISTEN state on PORT.
port_listening() {
    hex=$(printf '%04X' "$1")
    cat /proc/net/tcp /proc/net/tcp6 2>/dev/null | awk -v suffix=":$hex" '
        $4 == "0A" && length($2) >= length(suffix) \
            && substr($2, length($2) - length(suffix) + 1) == suffix { found = 1 }
        END { exit found ? 0 : 1 }'
}

# wait_port PORT PID SECONDS: polls for a listening socket while PID lives.
wait_port() {
    i=0
    while [ "$i" -lt $(($3 * 2)) ]; do
        if port_listening "$1"; then
            return 0
        fi
        alive "$2" || return 1
        sleep 0.5
        i=$((i + 1))
    done
    return 1
}

# connect_ok PORT: a TCP connect to 127.0.0.1:PORT succeeds (skipped without bash).
connect_ok() {
    if ! command -v bash >/dev/null 2>&1; then
        return 0
    fi
    bash -c "exec 3<>/dev/tcp/127.0.0.1/$1" 2>/dev/null
}

# sleep_until START_EPOCH SECONDS: sleeps until SECONDS have passed since START_EPOCH.
sleep_until() {
    now=$(date +%s)
    rem=$(($1 + $2 - now))
    if [ "$rem" -gt 0 ]; then
        sleep "$rem"
    fi
}

# wait_window DISPLAY TITLE SECONDS: prints the id of the first window named TITLE.
wait_window() {
    i=0
    while [ "$i" -lt $(($3 * 2)) ]; do
        wid=$(DISPLAY="$1" xwininfo -root -tree 2>/dev/null | grep -F "\"$2\"" | head -n 1 \
            | sed -n 's/^[[:space:]]*\(0x[0-9a-fA-F]*\).*/\1/p')
        if [ -n "$wid" ]; then
            printf '%s\n' "$wid"
            return 0
        fi
        sleep 0.5
        i=$((i + 1))
    done
    return 1
}

# wait_log LOGFILE PATTERN SECONDS PID: polls a log file for a fixed string.
wait_log() {
    i=0
    while [ "$i" -lt $(($3 * 2)) ]; do
        if grep -F -q "$2" "$1" 2>/dev/null; then
            return 0
        fi
        alive "$4" || return 1
        sleep 0.5
        i=$((i + 1))
    done
    return 1
}

# take_screenshot DISPLAY WINDOW_ID OUT_FILE: window capture, or the root window without an id.
take_screenshot() {
    if [ -n "$2" ]; then
        DISPLAY="$1" import -window "$2" "$3"
    else
        DISPLAY="$1" import -window root "$3"
    fi
}

# start_app LOGFILE CMD...: starts CMD in its own session, stdout and stderr to LOGFILE.
# Sets LAST_PID to the pid of CMD (setsid execs in place for a background job).
start_app() {
    logfile=$1
    shift
    setsid "$@" >"$logfile" 2>&1 &
    LAST_PID=$!
}

# stop_app PID: terminates the session of PID, then kills it if it is still there.
stop_app() {
    kill -TERM -- "-$1" 2>/dev/null || kill -TERM "$1" 2>/dev/null || true
    i=0
    while [ "$i" -lt 25 ]; do
        alive "$1" || break
        sleep 0.2
        i=$((i + 1))
    done
    kill -KILL -- "-$1" 2>/dev/null || kill -KILL "$1" 2>/dev/null || true
    wait "$1" 2>/dev/null || true
}

# log_tail FILE LINES: copies the end of a log into the host log.
log_tail() {
    if [ -f "$1" ]; then
        log "last $2 lines of $1:"
        tail -n "$2" "$1" | while IFS= read -r line; do
            log "  $line"
        done
    fi
}
