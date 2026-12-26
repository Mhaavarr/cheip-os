#!/bin/sh
# Called by run.sh in a network of its own: two cables with the phone's names,
# a server on ports 22 and 80, postmarketOS's kind of rules plus ours.
ip link set lo up
ip netns add pc 2>/dev/null
n=1
for i in usb0 wlan0; do
	ip link add $i type veth peer name p$n; ip link set p$n netns pc
	ip addr add 10.9.$n.1/24 dev $i; ip link set $i up
	ip netns exec pc ip addr add 10.9.$n.2/24 dev p$n; ip netns exec pc ip link set p$n up
	n=$((n + 1))
done
nft -f - <<R || exit 1
table inet filter { chain input { type filter hook input priority 0; policy drop; tcp dport { 22, 80 } accept; ct state established accept; meta l4proto { icmp, ipv6-icmp } accept; }; }
R
nft -f "$1" || exit 1
python3 -c "
import socket,time
s=[]
for p in (22,80):
    x=socket.create_server(('0.0.0.0',p)); s.append(x)
time.sleep(9)" & w=$!
sleep 1
t() { ip netns exec pc python3 -c "
import socket,sys
try: socket.create_connection(('$1',$2),2); print('open',end='')
except OSError: print('closed',end='')"; }
echo "usb0:22=$(t 10.9.1.1 22) wlan0:22=$(t 10.9.2.1 22) wlan0:80=$(t 10.9.2.1 80)"
kill $w; ip netns del pc
