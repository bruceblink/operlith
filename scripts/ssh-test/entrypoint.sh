#!/bin/sh
set -eu

install -d -m 0700 -o operlith -g operlith /home/operlith/.ssh
install -m 0600 -o operlith -g operlith /run/operlith-authorized_keys /home/operlith/.ssh/authorized_keys
install -d -m 0755 -o operlith -g operlith /home/operlith/operlith-fixture
ssh-keygen -A

exec /usr/sbin/sshd -D -e
