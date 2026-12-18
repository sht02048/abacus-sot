#!/bin/sh
# run-orig.sh — Debian 12 x86-64 컨테이너 안의 abacus C++ 원본으로 명령을 실행한다.
# 현재 폴더를 컨테이너의 /tmp/abacus-fx 로 마운트하고 그 안에서 실행한다.
# stdout / stderr / 종료 코드를 그대로 돌려준다.
#
# 사용 예:
#   cd /Users/minsug/orca/abacus-lab/C
#   TZ=UTC /Users/minsug/orca/abacus-linux/run-orig.sh --columns 80 --now 2025-06-01 -f t.dat bal
#   echo 'bal' | /Users/minsug/orca/abacus-linux/run-orig.sh -f t.dat     # stdin 전달(기본: 터미널 아님)
#   ABACUS_TTY=1 run-orig.sh -f t.dat                                   # 대화형 REPL(stderr 합쳐짐)
#   ABACUS_SHELL=1 run-orig.sh 'abacus -f t.dat bal | head -3'          # 셸 명령으로 실행
#
# 환경 변수: TZ, LANG, LC_ALL, COLUMNS 는 설정돼 있으면 컨테이너로 넘긴다(기본 TZ/LANG 없음).
#            ABACUS_CONTEXT(기본 colima-abacus), ABACUS_IMAGE(기본 abacus-orig:debian12)
set -u
PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
CTX="${ABACUS_CONTEXT:-colima-abacus}"
IMG="${ABACUS_IMAGE:-abacus-orig:debian12}"

envs=""
for v in TZ LANG LC_ALL COLUMNS; do
  eval "val=\${$v-__unset__}"
  [ "$val" != "__unset__" ] && envs="$envs -e $v"
done
# ABACUS_ENV_FILE: KEY=VALUE 파일(docker --env-file 형식)을 컨테이너 환경으로 넘긴다(record-fixture.sh 의 env).
[ -n "${ABACUS_ENV_FILE:-}" ] && envs="$envs --env-file $ABACUS_ENV_FILE"

# 기본은 -i(파이프)만: stdout/stderr 가 섞이지 않고 원본은 "터미널 아님" 상태로 돈다.
# ABACUS_TTY=1 이면 -it 로 터미널을 붙인다(이때 docker 가 stderr 를 stdout 에 합친다).
if [ "${ABACUS_TTY:-0}" = "1" ]; then tty="-it"; else tty="-i"; fi

if [ "${ABACUS_SHELL:-0}" = "1" ]; then
  # shellcheck disable=SC2086
  exec docker --context "$CTX" run --rm $tty --platform linux/amd64 $envs \
    -v "$PWD":/tmp/abacus-fx -w /tmp/abacus-fx "$IMG" sh -c "$*"
else
  # shellcheck disable=SC2086
  exec docker --context "$CTX" run --rm $tty --platform linux/amd64 $envs \
    -v "$PWD":/tmp/abacus-fx -w /tmp/abacus-fx "$IMG" abacus "$@"
fi
