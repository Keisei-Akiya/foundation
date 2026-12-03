#!/bin/sh
# Configure Hermes to use its TUI interface when requested.
set -eu

hermes_home=${1:?usage: configure-tui-interface.sh HERMES_HOME}

quoted_home="'"
remaining="$hermes_home"
while :; do
  case "$remaining" in
    *\'*)
      prefix=${remaining%%\'*}
      quoted_home="${quoted_home}${prefix}'\\''"
      remaining=${remaining#*\'}
      ;;
    *)
      quoted_home="${quoted_home}${remaining}'"
      break
      ;;
  esac
done
manual_command="HERMES_HOME=$quoted_home hermes config set display.interface tui"
if ! ( : </dev/tty ) 2>/dev/null; then
  printf 'Hermes TUI setup was skipped because no controlling terminal is available. Run this command to enable it:\n%s\n' "$manual_command"
  exit 0
fi
exec 3<>/dev/tty

while :; do
  printf 'Set Hermes display.interface to tui? [Y/n] ' >&3
  if ! IFS= read -r answer <&3; then
    printf '\nNo answer was received. Run this command to enable Hermes TUI:\n%s\n' "$manual_command" >&3
    exec 3>&-
    exit 0
  fi
  case "$answer" in
    ''|y|Y)
      if HERMES_HOME="$hermes_home" hermes config set display.interface tui; then
        printf 'Hermes display.interface is set to tui.\n' >&3
      else
        printf 'install.sh: Hermes config set display.interface tui failed; the setting was not confirmed.\n' >&2
        exec 3>&-
        exit 1
      fi
      exec 3>&-
      exit 0 ;;
    n|N)
      printf 'Hermes display.interface was left unchanged. Foundation TUI widgets require the Hermes TUI interface.\n' >&3
      exec 3>&-
      exit 0 ;;
    *) printf 'Please answer y or n.\n' >&3 ;;
  esac
done
