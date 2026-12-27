#!/bin/bash
# Written by Atmos.
#
# Updates Omarchy by itself, every night. atmos-update.service runs this, as you where it says
# ready and update, and as root where it says allow and revoke. "install" sets that up for a user, and "remove"
# takes it all away again.

rule=/etc/sudoers.d/zz-atmos-update
units=/etc/systemd/system

case ${1:-} in
install)
  set -e
  getent group atmos-update >/dev/null || groupadd --system atmos-update
  cat >"$units/atmos-update.service" <<UNIT
# Written by Atmos.
[Unit]
Description=Update Omarchy by itself
After=network-online.target

[Service]
Type=oneshot
User=$2
SupplementaryGroups=atmos-update
ExecCondition=$0 ready
ExecStartPre=+$0 allow
ExecStart=$0 update
ExecStopPost=+$0 revoke
UNIT
  cat >"$units/atmos-update.timer" <<UNIT
# Written by Atmos.
[Unit]
Description=Update Omarchy every night

[Timer]
OnCalendar=*-*-* 04:00
Persistent=true
RandomizedDelaySec=30min

[Install]
WantedBy=timers.target
UNIT
  chmod 644 "$units"/atmos-update.{service,timer}
  systemctl daemon-reload
  systemctl enable --now --quiet atmos-update.timer
  ;;
ready)
  # The update needs the desktop, enough power to finish and the network. Any of them may come
  # later in the day.
  export XDG_RUNTIME_DIR=/run/user/$UID
  for ((try = 0; try < 100; try++)); do
    if systemctl --user --quiet is-active graphical-session.target && systemd-ac-power; then
      checkupdates >/dev/null 2>&1
      case $? in
      0) exit 0 ;;
      2) exit 1 ;; # there are none
      esac
    fi
    sleep 300
  done
  exit 1
  ;;
allow)
  # Nobody is there to type a password. Only what the service starts is in this group, so nothing
  # else gets more than it had.
  umask 0227
  echo '%atmos-update ALL=(ALL:ALL) NOPASSWD: ALL' >"$rule"
  ;;
revoke)
  rm -f "$rule"
  ;;
update)
  export XDG_RUNTIME_DIR=/run/user/$UID
  set -a
  eval "$(systemctl --user show-environment)"
  set +a
  omarchy-update -y && exit
  omarchy-notification-send -u critical "The automatic update stopped" "Run omarchy update to see why."
  exit 1
  ;;
remove)
  if [[ -e $rule && $(systemctl show --property=ActiveState --value atmos-update.service) == activating ]]; then
    echo "an update is running, so try again when it is done" >&2
    exit 1
  fi
  systemctl disable --now --quiet atmos-update.timer
  systemctl stop --quiet atmos-update.service
  rm -f "$rule" "$units"/atmos-update.{service,timer} "$0"
  systemctl daemon-reload
  systemctl reset-failed --quiet atmos-update.service 2>/dev/null
  groupdel atmos-update 2>/dev/null
  exit 0
  ;;
*)
  echo "Usage: $0 install USER|ready|allow|update|revoke|remove" >&2
  exit 2
  ;;
esac
