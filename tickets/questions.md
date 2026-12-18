# 질문

모두 답함 — 판단이 필요한 차이는 없음. 매뉴얼·용어집과 다른 곳은 [매뉴얼보다 실행 결과](../sot/decisions/runtime-over-manual.md)대로 실행 결과를 따르면 된다. 아래 답의 동작 사실은 fixture 로 고정할 후보다(표시: fixture 후보).

## 원본 실행으로 확인할 것

공통 기반 티켓에서 처리한다.

- Effective Date 를 켜는 옵션 이름. `doc/GLOSSARY.md` 는 `--effective-date`, `doc/abacus.1` 은 `--effective` 와 `--aux-date` 라고 적는다. 원본이 실제로 받는 이름은 무엇인가.
  - 답(원본 실행, analysis D): `--effective` 와 `--aux-date` 가 같은 옵션이다(src/report.cc:1728). `--effective-date` 는 Illegal option, exit 1. fixture 후보.
- Init File 후보 위치가 `doc/abacus.1` 의 FILES 절에 세 곳 있다. 여럿이 있을 때 어느 것을 읽는가.
  - 답(원본 실행, analysis D): 처음 존재하는 하나만 읽는다. 순서는 XDG → `~/.config` → `~/.abacusrc` → 매뉴얼에 없는 `./.abacusrc`. [init-file-lookup](../sot/rules/init-file-lookup.md). fixture 후보.
- 범위 밖 기능에 닿는 명령과 옵션(`python`, `--import`)을 받았을 때 표준 출력, 표준 오류, 종료 코드는 무엇인가.
  - 답(원본 실행, analysis D): stdout 은 비고 exit 1. `python` 은 장부를 먼저 읽은 뒤 모르는 명령 오류, `--import` 는 모르는 옵션 오류, 장부의 `python` 지시어는 파싱 오류. [out-of-scope](../sot/rules/out-of-scope.md). fixture 후보.
- Pre-command 목록과 Debug Command 목록이 상당 부분 겹친다. 같은 분류인가, 겹치지 않는 명령은 분개장과 Init File 을 읽는가.
  - 답(원본 실행, analysis D): 같은 분류가 아니다. pre-command 는 코드의 PRECOMMAND 목록이고, 장부는 안 읽지만 init·환경 변수는 읽는다. 겹치지 않는 `reload` 는 장부를 읽는다. [pre-command-reads-init](../sot/rules/pre-command-reads-init.md). fixture 후보.
- Account Type 을 프로그램이 계정마다 저장하거나 강제하는가. `doc/GLOSSARY.md` 는 일반 회계 용어로만 설명한다.
  - 답(원본 실행, analysis D): 저장도 강제도 하지 않는다. `account` 지시어 아래 `type …` 줄은 조용히 무시된다(lab `abacus-lab/D/atype.dat`). fixture 후보.
- `doc/abacus.1` 안의 불일치.
  - `--forecast-while` 이 목록에 없는 `--forecast` 의 별칭으로 적혀 있다.
    - 답(원본 실행, analysis D): 둘 다 같은 옵션으로 동작한다. fixture 후보.
  - `--primary-date` 가 목록에 없는 `--actual-dates` 의 별칭으로 적혀 있다.
    - 답(원본 실행, analysis D): 둘 다 같은 옵션이고 출력이 같다. fixture 후보.
  - `--add-budget` 과 `--unbudgeted` 의 설명이 같다.
    - 답(원본 실행, analysis D): 동작이 다르다. `--add-budget` 은 예산 거래와 실제 거래를 모두, `--unbudgeted` 는 예산 없는 계정만 보인다. 매뉴얼의 `--add-budget` 설명이 틀렸다(lab `abacus-lab/D/budget.dat`). fixture 후보.
  - 명령 목록에 없는 `tags` 와 `pricesdb` 가 옵션 설명에 나온다.
    - 답(원본 실행, analysis D): 둘 다 실제 명령이다. `pricesdb` 는 `pricedb` 의 별칭이다. fixture 후보.
