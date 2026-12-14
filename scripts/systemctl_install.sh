#!/bin/bash
# VERSION: 0.4.0
# AUTHORS: Ogekuri

#/**
# * @file systemctl_install.sh
# * @brief Installs, enables, and starts the user-level systemd unit
# *        eastronsdmmonitor.service (PRJ-011).
# * @details Resolves the eastronsdmmonitor binary (DES-122), renders the
# *          tracked unit template `scripts/eastronsdmmonitor.service` by
# *          substituting the binary path placeholder (DES-120), installs
# *          the result at `$HOME/.config/systemd/user/eastronsdmmonitor.service`
# *          (DES-121), and activates the unit through `systemctl --user`
# *          daemon-reload, enable, and restart, verifying `is-active` and
# *          printing the unit status (REQ-081). A repeated execution
# *          replaces the unit file and restarts the unit (REQ-082). The
# *          script validates `systemctl` and the reachability of the user
# *          manager before any unit action (DES-123), prints the linger
# *          hint when the user has linger disabled (REQ-085), and lists the
# *          lifecycle commands (REQ-086). Launcher progress and diagnostics
# *          go to stdout and stderr; no `|| true` or exit-code suppression
# *          is used anywhere.
# * @pre The script executes inside a user session owning a systemd user
# *      manager (a logged-in desktop session, `systemd --user`, or a
# *      `machinectl shell` login); any working directory.
# * @post On success the unit is enabled, active, and its status is printed;
# *       on failure the exit status is non-zero with a diagnostic.
# * @satisfies PRJ-011 REQ-081 REQ-082 REQ-085 REQ-086 DES-120 DES-121
# *            DES-122 DES-123
# */

#/**
# * @brief Enable strict error semantics for the whole installation.
# * @details `-E` propagates ERR traps into functions and subshells; `-e`
# *          aborts on the first failing command; `-u` rejects unset
# *          variables; `-o pipefail` fails a pipeline when any stage fails.
# */
set -Eeuo pipefail

#/**
# * @brief Resolve the absolute path of the executing script.
# * @details Canonicalizes all symlinks and relative components via
# *          `readlink -f`; the explicit `--` terminates option parsing.
# * @satisfies DES-120
# */
FULL_PATH=$(readlink -f -- "$0")
SCRIPT_DIR=$(dirname -- "${FULL_PATH}")

#/**
# * @brief Constants of the installation (DES-120, DES-121).
# * @details `UNIT_TEMPLATE` is the tracked unit file; `UNIT_FILE` is the
# *          installed copy under the user unit directory; the placeholder is
# *          replaced by the resolved binary path.
# */
readonly UNIT_NAME="eastronsdmmonitor.service"
readonly UNIT_TEMPLATE="${SCRIPT_DIR}/eastronsdmmonitor.service"
readonly UNIT_DIR="${HOME}/.config/systemd/user"
readonly UNIT_FILE="${UNIT_DIR}/${UNIT_NAME}"
readonly BINARY_NAME="eastronsdmmonitor"
readonly BINARY_PLACEHOLDER="__EASTRONSDMMONITOR_BIN__"
readonly CARGO_BIN_DIR="${HOME}/.cargo/bin"
readonly SYSTEMCTL_TOOL="systemctl"
readonly PHASE_LABEL="[SYSTEMCTL-INSTALL]"

#/**
# * @brief Temporary file holding the rendered unit; removed on every exit.
# * @details The trap fires on success, on failure, and on a signal.
# */
RENDERED_UNIT=""
cleanup() {
    if [ -n "${RENDERED_UNIT}" ] && [ -f "${RENDERED_UNIT}" ]; then
        rm -f -- "${RENDERED_UNIT}"
    fi
}
trap cleanup EXIT

#/**
# * @brief Print the command-line usage.
# * @details One optional operand: the path of the binary to install.
# */
usage() {
    echo "usage: $(basename -- "${FULL_PATH}") [binary path]"
}

#/**
# * @brief Abort with a diagnostic.
# * @details Prints `ERROR: <message>` on stderr and exits with status 1.
# * @param[in] message $1: diagnostic text.
# */
fail() {
    echo "ERROR: $1" >&2
    exit 1
}

#/**
# * @brief Validate the mandatory installation toolchain (DES-123).
# * @details `systemctl` drives every unit action; `readlink` and `dirname`
# *          resolve the script and binary paths. A missing tool aborts
# *          before any unit action with a named diagnostic.
# */
for install_tool in systemctl readlink dirname mktemp; do
    if ! command -v "${install_tool}" > /dev/null 2>&1; then
        echo "ERROR: Required tool not found: ${install_tool}" >&2
        exit 1
    fi
done

#/**
# * @brief Validate the reachability of the systemd user manager (DES-123).
# * @details `systemctl --user show-environment` fails when no user manager
# *          runs for the invoking user (no login session, no `XDG_RUNTIME_DIR`
# *          bus); the explicit `if !` guard prevents `set -e` from aborting
# *          before the diagnostic is printed.
# */
if ! "${SYSTEMCTL_TOOL}" --user show-environment > /dev/null 2>&1; then
    echo "ERROR: the systemd user manager is not reachable for $(id -un); run the script inside a user session." >&2
    exit 1
fi

#/**
# * @brief Resolve the binary path (DES-122).
# * @details The optional first operand wins when it names an executable
# *          file; otherwise `PATH` is searched through `command -v`, then
# *          `$HOME/.cargo/bin/eastronsdmmonitor`; the winner is
# *          canonicalized through `readlink -f`. No argument beyond the
# *          first is accepted.
# */
if [ "$#" -gt 1 ]; then
    usage
    fail "too many arguments: at most one binary path is accepted."
fi
if [ "$#" -eq 1 ]; then
    if [ ! -f "$1" ] || [ ! -x "$1" ]; then
        fail "the given binary is not an executable file: $1"
    fi
    BINARY_PATH=$(readlink -f -- "$1")
elif command -v "${BINARY_NAME}" > /dev/null 2>&1; then
    BINARY_PATH=$(readlink -f -- "$(command -v "${BINARY_NAME}")")
elif [ -x "${CARGO_BIN_DIR}/${BINARY_NAME}" ]; then
    BINARY_PATH=$(readlink -f -- "${CARGO_BIN_DIR}/${BINARY_NAME}")
else
    usage
    fail "binary not found on PATH or at ${CARGO_BIN_DIR}/${BINARY_NAME}; pass its path as the first argument."
fi
if [ ! -x "${BINARY_PATH}" ]; then
    fail "the resolved binary is not executable: ${BINARY_PATH}"
fi
if [ ! -f "${UNIT_TEMPLATE}" ]; then
    fail "unit template not found: ${UNIT_TEMPLATE}"
fi
echo "${PHASE_LABEL} binary: ${BINARY_PATH}"

#/**
# * @brief Render the unit template with the resolved binary path (DES-120).
# * @details Reads the template, replaces every placeholder occurrence with
# *          the binary path through the bash literal substitution (no
# *          regular-expression metacharacters apply), writes the result into
# *          a temporary file, and verifies that the `ExecStart` line carries
# *          the binary path followed by the `service` subcommand.
# */
RENDERED_UNIT=$(mktemp)
UNIT_CONTENT=$(<"${UNIT_TEMPLATE}")
UNIT_CONTENT=${UNIT_CONTENT//"${BINARY_PLACEHOLDER}"/"${BINARY_PATH}"}
printf '%s\n' "${UNIT_CONTENT}" > "${RENDERED_UNIT}"
if ! grep -q -F -- "ExecStart=${BINARY_PATH} service" "${RENDERED_UNIT}"; then
    fail "the rendered unit lacks ExecStart=${BINARY_PATH} service; check the template placeholder."
fi

#/**
# * @brief Install the rendered unit file (DES-121).
# * @details Creates the user unit directory when absent and installs the
# *          rendered unit with mode 0644, replacing any previous copy
# *          (REQ-082).
# */
mkdir -p -- "${UNIT_DIR}"
if ! install -m 0644 -- "${RENDERED_UNIT}" "${UNIT_FILE}"; then
    fail "cannot install the unit file: ${UNIT_FILE}"
fi
echo "${PHASE_LABEL} installed unit file: ${UNIT_FILE}"

#/**
# * @brief Activate the unit (REQ-081, REQ-082).
# * @details `daemon-reload` loads the installed unit, `enable` creates the
# *          `default.target` want, and `restart` starts the unit or restarts
# *          the running instance so a repeated installation converges to the
# *          installed unit; `is-active` verifies the outcome before the
# *          status is printed.
# */
"${SYSTEMCTL_TOOL}" --user daemon-reload
"${SYSTEMCTL_TOOL}" --user enable "${UNIT_NAME}"
"${SYSTEMCTL_TOOL}" --user restart "${UNIT_NAME}"
if ! "${SYSTEMCTL_TOOL}" --user is-active --quiet "${UNIT_NAME}"; then
    echo "ERROR: unit ${UNIT_NAME} is not active after the restart; inspect: journalctl --user -u ${UNIT_NAME}" >&2
    if ! "${SYSTEMCTL_TOOL}" --user status --no-pager --lines=0 "${UNIT_NAME}" >&2; then
        echo "WARN: unit status unavailable for ${UNIT_NAME}." >&2
    fi
    exit 1
fi
echo "${PHASE_LABEL} unit active: ${UNIT_NAME}"

#/**
# * @brief Print the unit status (REQ-081).
# * @details `--lines=0` suppresses the journal tail; a non-zero status exit
# *          (inactive, failed) is reported without aborting because
# *          `is-active` already verified the activation.
# */
if ! "${SYSTEMCTL_TOOL}" --user status --no-pager --lines=0 "${UNIT_NAME}"; then
    echo "WARN: systemctl status returned a non-zero exit for ${UNIT_NAME}." >&2
fi

#/**
# * @brief Print the linger hint (REQ-085).
# * @details The unit starts at boot only when linger is enabled for the
# *          user; `loginctl show-user` reports the setting and the hint is
# *          printed when it is disabled or unreadable.
# */
if command -v loginctl > /dev/null 2>&1; then
    USER_NAME=$(id -un)
    LINGER=$(loginctl show-user "${USER_NAME}" -p Linger --value 2> /dev/null || echo "no")
    if [ "${LINGER}" != "yes" ]; then
        echo "${PHASE_LABEL} hint: enable linger so the unit starts at boot: loginctl enable-linger ${USER_NAME}"
    fi
fi

#/**
# * @brief Print the lifecycle commands (REQ-086).
# * @details Lists the systemd-level and the in-process restart commands and
# *          the journal follow command.
# */
cat <<EOF
${PHASE_LABEL} lifecycle commands:
  systemctl --user status eastronsdmmonitor.service
  systemctl --user stop eastronsdmmonitor.service        (SIGTERM: soft stop of every thread)
  systemctl --user reload eastronsdmmonitor.service      (SIGHUP: configuration reload)
  systemctl --user kill --signal=SIGUSR1 eastronsdmmonitor.service   (soft restart: threads restart in-process)
  systemctl --user kill --signal=SIGUSR2 eastronsdmmonitor.service   (hard restart: exit 3, systemd restarts)
  systemctl --user restart eastronsdmmonitor.service     (systemd-level hard restart)
  journalctl --user -u eastronsdmmonitor.service -f
EOF
echo "${PHASE_LABEL} installation completed successfully."
