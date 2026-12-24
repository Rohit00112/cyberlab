#!/usr/bin/env bash
# usage: run.sh BASE LABEL. Closed-loop load with ab: 20 keep-alive clients, 3000 requests, after a 300 request warm-up.
B=$1; TOK=$(curl -s "http://127.0.0.1:18080/realms/cyberlab/mint?who=student"); curl -s -o /dev/null -H "Authorization: Bearer $TOK" $B/api/v1/auth/me
for p in "/api/v1/health" "/api/v1/auth/me" "/api/v1/challenges?limit=50" "/api/v1/leaderboard?limit=50" "/api/v1/skills" "/api/v1/skills/me" "/api/v1/submissions/stats" "/api/v1/recommendations/challenges?limit=6"; do
  ab -q -k -n 300 -c 20 -H "Authorization: Bearer $TOK" "$B$p" >/dev/null 2>&1
  ab -q -k -n ${N:-3000} -c 20 -H "Authorization: Bearer $TOK" "$B$p" 2>/dev/null | awk -v p="$p" '/Requests per second/{r=$4}/ 50%/{a=$2}/ 95%/{b=$2}/ 99%/{c=$2}/Non-2xx/{n=$3}/Failed requests/{f=$3}END{printf "%-44s rps=%-9s p50=%-5s p95=%-5s p99=%-5s non2xx=%s\n",p,r,a,b,c,n+0}'
done
