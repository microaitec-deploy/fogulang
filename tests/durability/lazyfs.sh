#!/bin/sh
# Power-cut test of fs.writeAtomic under LazyFS (https://github.com/dsrhaslab/lazyfs),
# a FUSE file system that keeps written data in its own cache until it is synced
# and, on `lazyfs::clear-cache`, throws away everything not synced: what a power
# cut does to a disk's page cache.
#
#   docker run --rm --privileged -v <lang>:/src -v <dir with a linux fogu>:/bin-fogu \
#       ubuntu:22.04 sh /src/tests/durability/lazyfs.sh [rounds]
#
# Each round: mount, run writer.fg in a mode, cut the power at a random moment
# (kill the writer, clear LazyFS's cache), read what survived.
#   atomic  fs.writeAtomic                  must survive whole, never older than a version that returned
#   plain   fs.writeText(..., {sync: true}) synced, but truncated first: a cut can leave nothing
#   nosync  fs.writeText without sync       a cut loses what the program believed written
set -eu
rounds=${1:-30}
export DEBIAN_FRONTEND=noninteractive
if [ ! -x /opt/lazyfs/lazyfs/build/lazyfs ]; then
    apt-get update -q >/dev/null
    apt-get install -y -q git g++ cmake make libfuse3-dev fuse3 python3 >/dev/null
    git clone -q --depth 1 https://github.com/dsrhaslab/lazyfs /opt/lazyfs
    (cd /opt/lazyfs/libs/libpcache && ./build.sh >/dev/null)
    (cd /opt/lazyfs/lazyfs && ./build.sh >/dev/null)
fi
fogu=/bin-fogu/fogu
mkdir -p /lazy/root /lazy/mnt
cat > /lazy/config.toml <<CFG
[faults]
fifo_path="/lazy/faults.fifo"
[cache]
apply_eviction=false
[cache.simple]
custom_size="1gb"
blocks_per_page=1
[filesystem]
log_all_operations=false
logfile=""
CFG

mount_lazy() {
    rm -f /lazy/faults.fifo; mkfifo /lazy/faults.fifo
    /opt/lazyfs/lazyfs/build/lazyfs /lazy/mnt --config-path /lazy/config.toml -o allow_other -o modules=subdir -o subdir=/lazy/root -f >/lazy/lazyfs.log 2>&1 &
    LAZY=$!
    for i in $(seq 50); do mountpoint -q /lazy/mnt && return; sleep 0.1; done
    echo "lazyfs did not mount"; cat /lazy/lazyfs.log; exit 1
}
umount_lazy() { fusermount3 -u /lazy/mnt 2>/dev/null || umount -l /lazy/mnt; wait $LAZY 2>/dev/null || true; }

for mode in atomic plain nosync; do
    torn=0; stale=0; lost=0
    rm -rf /lazy/root/*
    for r in $(seq "$rounds"); do
        mount_lazy
        $fogu /src/tests/durability/writer.fg /lazy/mnt/data.txt $mode 2000000 >/dev/null 2>/lazy/writer.err &
        W=$!
        sleep "$(python3 -c 'import random; print(random.uniform(0.3, 1.5))')"
        kill -9 $W 2>/dev/null || { echo "writer stopped by itself:"; cat /lazy/writer.err; exit 1; }
        wait $W 2>/dev/null || true
        # the power cut: everything not synced is gone
        echo "lazyfs::clear-cache" > /lazy/faults.fifo
        sleep 0.3
        res=$(python3 /src/tests/durability/check.py /lazy/mnt/data.txt)
        umount_lazy
        case $res in
            ok*) ;;
            torn*) torn=$((torn+1)) ;;
            stale*) stale=$((stale+1)) ;;
            missing*) lost=$((lost+1)) ;;
        esac
        [ "$mode" = atomic ] && [ "${res%% *}" != ok ] && echo "  atomic round $r: $res"
    done
    echo "$mode: $rounds power cuts, $torn torn, $stale older than returned, $lost lost"
done
