#!/bin/sh
# record-fixture.sh — Debian 12 원본으로 fixture 하나의 기대값을 기록한다.
# 사용: scripts/record-fixture.sh rust/tests/fixtures/<영역>/<이름> [...]
# fixture 폴더 구성(입력):
#   cmd     abacus 뒤에 붙는 인자 한 줄(sh 따옴표 규칙). 예: --columns 80 -f t.dat bal
#   env     (선택) KEY=VALUE 줄들(따옴표·변수 확장 없음, docker --env-file 형식). 없으면 TZ=UTC, LANG=C
#           있으면 TZ 등 필요한 값을 모두 적는다. HOME·XDG_CONFIG_HOME·ABACUS_* 도 컨테이너에 그대로 넘어간다.
#   stdin   (선택) 표준 입력으로 넣을 내용. 없으면 빈 입력(터미널 아님)
#   그 밖의 파일: 장부 등 입력. 폴더가 컨테이너의 /tmp/abacus-fx 로 마운트된다.
# 기록(출력): stdout, stderr, exit_code
# 원본 이미지 준비: scripts/linux/Dockerfile, 실행: scripts/linux/run-orig.sh (colima 프로필 abacus)
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd)
RUN="$ROOT/scripts/linux/run-orig.sh"
for d in "$@"; do
  [ -f "$d/cmd" ] || { echo "skip $d: cmd 없음" >&2; continue; }
  (
    cd "$d" || exit 1
    rm -f stdout stderr exit_code
    # env 는 호스트 셸에 넣지 않고 docker --env-file 로 컨테이너에만 넘긴다(HOME 등을 바꿔도 docker 가 안 깨지게).
    if [ -f env ]; then export ABACUS_ENV_FILE="$PWD/env"; else export TZ=UTC LANG=C; fi
    args=$(cat cmd)
    if [ -f stdin ]; then in=stdin; else in=/dev/null; fi
    eval "set -- $args"
    "$RUN" "$@" < "$in" > stdout 2> stderr
    echo $? > exit_code
    echo "recorded $d (exit $(cat exit_code))"
  )
done
