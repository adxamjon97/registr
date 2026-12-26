#!/bin/sh
# Whether an image works: starts it as it should live (read-only, no rights), makes a user, asks a service, stops it. deploy/smoke.sh <image> [<configuration>]
set -eu
image=$1 conf=$(cd "${2:-$(dirname "$0")/../examples/savdo}" && pwd)
n=registr-smoke-$$
trap 'docker rm -f "$n" > /dev/null 2>&1 || true; docker volume rm "$n" > /dev/null 2>&1 || true' EXIT
word=$(od -An -N12 -tx1 /dev/urandom | tr -d ' \n')
safe="--read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges -v $n:/data -v $conf:/conf:ro"
docker volume create "$n" > /dev/null
# shellcheck disable=SC2086 # these are several words
docker run --rm $safe -e REGISTR_NEW_PASSWORD="$word" "$image" user /conf /data/registr.db smoke Администратор
# shellcheck disable=SC2086
docker run -d --name "$n" $safe -e REGISTR_USER=smoke -e REGISTR_PASSWORD="$word" "$image" > /dev/null
k=0; until docker exec "$n" registr health; do k=$((k + 1)); [ $k -lt 30 ] || { docker logs "$n"; exit 1; }; sleep 1; done
[ "$(docker exec "$n" id -u)" != 0 ]
a=$(docker exec -e WORD="smoke:$word" "$n" bash -c 'exec 3<> /dev/tcp/127.0.0.1/8080; printf "GET /hs/stock/version HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nAuthorization: Basic %s\r\n\r\n" "$(printf %s "$WORD" | base64 -w0)" >&3; cat <&3')
case $a in *version*) ;; *) echo "a strange answer: $a"; exit 1 ;; esac
docker stop -t 30 "$n" > /dev/null
[ "$(docker inspect -f '{{.State.ExitCode}}' "$n")" = 0 ] || { docker logs "$n"; exit 1; }
echo "the image works: $image"
