#!/bin/bash
# Ten separate "PCs" on one virtual switch (Linux network namespaces, needs root):
# do they find each other without help, notice one that leaves, and one whose cable is pulled?
B=$(dirname "$0")/../target/debug/filezy-headless; N=${1:-10}; D=$(mktemp -d)
clean() { kill $(jobs -p) 2>/dev/null; for i in $(seq $N); do ip netns del fz$i 2>/dev/null; done; ip link del fzbr 2>/dev/null; }
trap clean EXIT
ip link add fzbr type bridge && ip link set fzbr up || { echo "no network namespaces here"; exit 2; }
for i in $(seq $N); do
  ip netns add fz$i; ip link add fzv$i type veth peer name eth0 netns fz$i; ip link set fzv$i master fzbr up
  ip netns exec fz$i sh -c "ip link set lo up; ip addr add 192.168.77.$i/24 broadcast 192.168.77.255 dev eth0; ip link set eth0 up; ip route add default via 192.168.77.254"
done
for i in $(seq $N); do ip netns exec fz$i $B --dir $D/$i --name PC-$i > $D/$i.out & P[$i]=$!; done
see() { # what PC $1 sees
  local u=$(sed 's/.*"owner":"\([^"]*\)".*/\1/' $D/$1.out); ip netns exec fz$1 curl -s --noproxy '*' -c $D/c$1 -b $D/c$1 -o /dev/null "$u"; ip netns exec fz$1 curl -s --noproxy '*' -b $D/c$1 "${u%%/\?*}/x/peers" | grep -o '"name":"[^"]*"' | wc -l; }
wait_for() { local t0=$(date +%s%N); for k in $(seq 200); do ok=1; for i in $2; do [ "$(see $i)" = $1 ] || ok=0; done; [ $ok = 1 ] && { echo "$3: $(( ($(date +%s%N)-t0)/1000000 )) ms"; return; }; sleep 0.2; done; echo "FAILED: $3"; for i in $2; do echo "PC-$i sees $(see $i)"; done; exit 1; }
sleep 0.5
wait_for $((N-1)) "$(seq -s' ' $N)" "everyone sees everyone"
kill -9 ${P[$N]}; wait_for $((N-2)) "$(seq -s' ' $((N-1)))" "a PC that crashed is gone"
ip link set fzv1 down; wait_for 0 1 "a PC without network sees nobody"; ip link set fzv1 up; wait_for $((N-2)) "1 2 3" "it is back after the cable is"
echo DISCOVERY OK
