#!/bin/bash
# VERSION: 0.4.5
# AUTHORS: Ogekuri

#/**
# * @file systemctl_uninstall.sh
# * @brief Stops, disables, and removes the user-level systemd unit
# *        eastronsdmmonitor.service (PRJ-012).
# * @details Reverses `scripts/systemctl_install.sh`: stops the unit when it
# *          is active, disables it when it is enabled, removes
# *          `$HOME/.config/systemd/user/eastronsdmmonitor.service`, runs
# *          `systemctl --user daemon-reload`, and clears the failed state
# *          when the unit is failed (REQ-083). An absent or inactive unit is
# *          a successful no-op (REQ-084), so repeated executions converge to
# *          the same state. The script validates `systemctl` and the
# *          reachability of the user manager before any unit action
# *          (DES-123). Diagnostics go to stderr; no `|| true` or
# *          exit-code suppression is used anywhere.
# * @pre The script executes inside a user session owning a systemd user
# *      manager; any working directory.
# * @post On success the unit file is absent and the unit is not loaded; on
# *       failure the exit status is non-zero with a diagnostic.
# * @satisfies PRJ-012 REQ-083 REQ-084 DES-121 DES-123
# */

#/**
# * @brief Enable strict error semantics for the whole removal.
# * @details `-E` propagates ERR traps into functions and subshells; `-e`
# *          aborts on the first failing command; `-u` rejects unset
# *          variables; `-o pipefail` fails a pipeline when any stage fails.
# */
set -Eeuo pipefail

#/**
# * @brief Constants of the removal (DES-121).
# * @details `UNIT_FILE` is the installed copy under the user unit directory.
# */
readonly UNIT_NAME="eastronsdmmonitor.service"
readonly UNIT_DIR="${HOME}/.config/systemd/user"
readonly UNIT_FILE="${UNIT_DIR}/${UNIT_NAME}"
readonly SYSTEMCTL_TOOL="systemctl"
readonly PHASE_LABEL="[SYSTEMCTL-UNINSTALL]"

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
# * @brief Validate the mandatory removal toolchain (DES-123).
# * @details `systemctl` drives every unit action. A missing tool aborts
# *          before any unit action with a named diagnostic.
# */
if ! command -v "${SYSTEMCTL_TOOL}" > /dev/null 2>&1; then
    echo "ERROR: Required tool not found: ${SYSTEMCTL_TOOL}" >&2
    exit 1
fi

#/**
# * @brief Validate the reachability of the systemd user manager (DES-123).
# * @details `systemctl --user show-environment` fails when no user manager
# *          runs for the invoking user; the explicit `if !` guard prevents
# *          `set -e` from aborting before the diagnostic is printed.
# */
if ! "${SYSTEMCTL_TOOL}" --user show-environment > /dev/null 2>&1; then
    echo "ERROR: the systemd user manager is not reachable for $(id -un); run the script inside a user session." >&2
    exit 1
fi

#/**
# * @brief Reject unexpected arguments.
# * @details The removal takes no operand.
# */
if [ "$#" -gt 0 ]; then
    echo "usage: $(basename -- "$0")"
    fail "unexpected arguments: the removal takes no operand."
fi

#/**
# * @brief Stop the unit when it is active (REQ-083, REQ-084).
# * @details `systemctl stop` delivers `SIGTERM` and waits for the soft
# *          shutdown of every service thread; an inactive or unloaded unit
# *          is reported as a no-op instead of an error.
# */
if "${SYSTEMCTL_TOOL}" --user is-active --quiet "${UNIT_NAME}"; then
    "${SYSTEMCTL_TOOL}" --user stop "${UNIT_NAME}"
    echo "${PHASE_LABEL} stopped unit: ${UNIT_NAME}"
else
    echo "${PHASE_LABEL} unit inactive or not loaded; nothing to stop: ${UNIT_NAME}"
fi

#/**
# * @brief Disable the unit when it is enabled (REQ-083, REQ-084).
# * @details `is-enabled --quiet` exits zero only for an enabled unit; an
# *          absent or disabled unit is reported as a no-op.
# */
if "${SYSTEMCTL_TOOL}" --user is-enabled --quiet "${UNIT_NAME}"; then
    "${SYSTEMCTL_TOOL}" --user disable "${UNIT_NAME}"
    echo "${PHASE_LABEL} disabled unit: ${UNIT_NAME}"
else
    echo "${PHASE_LABEL} unit not enabled; nothing to disable: ${UNIT_NAME}"
fi

#/**
# * @brief Remove the installed unit file (REQ-083, REQ-084).
# * @details An absent file is reported as a no-op; a failing removal aborts
# *          non-zero with a diagnostic naming the file.
# */
if [ -f "${UNIT_FILE}" ]; then
    if ! rm -f -- "${UNIT_FILE}"; then
        fail "cannot remove the unit file: ${UNIT_FILE}"
    fi
    echo "${PHASE_LABEL} removed unit file: ${UNIT_FILE}"
else
    echo "${PHASE_LABEL} unit file absent; nothing to remove: ${UNIT_FILE}"
fi

#/**
# * @brief Reload the user manager and clear the failed state (REQ-083).
# * @details `daemon-reload` forgets the removed unit; `reset-failed` runs
# *          only when the unit is in the failed state so an unloaded unit
# *          stays a no-op (REQ-084).
# */
"${SYSTEMCTL_TOOL}" --user daemon-reload
if "${SYSTEMCTL_TOOL}" --user is-failed --quiet "${UNIT_NAME}"; then
    "${SYSTEMCTL_TOOL}" --user reset-failed "${UNIT_NAME}"
    echo "${PHASE_LABEL} reset failed state: ${UNIT_NAME}"
fi
echo "${PHASE_LABEL} removal completed successfully."
