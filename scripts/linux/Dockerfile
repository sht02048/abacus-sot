# abacus C++ 원본을 채점 환경과 같은 Debian 12 x86-64(linux/amd64)에서 빌드하는 재현용 Dockerfile
# 소스 준비: rsync -a --delete --exclude build/ --exclude .omc/ --exclude .git \
#              /Users/minsug/orca/abacus/ /Users/minsug/orca/abacus-linux/src-copy/
# 이미지 빌드: docker --context colima-abacus build --platform linux/amd64 \
#              -t abacus-orig:debian12 /Users/minsug/orca/abacus-linux
FROM --platform=linux/amd64 debian:12

ENV DEBIAN_FRONTEND=noninteractive
# README 기준: Boost(date_time iostreams regex), GMP, MPFR, libedit
RUN apt-get update && apt-get install -y --no-install-recommends \
        build-essential cmake \
        libboost-date-time-dev libboost-iostreams-dev libboost-regex-dev \
        libgmp-dev libmpfr-dev libedit-dev \
        tzdata time \
    && rm -rf /var/lib/apt/lists/*

COPY src-copy/ /opt/abacus/
WORKDIR /opt/abacus
RUN cmake -S . -B build -DCMAKE_BUILD_TYPE=Release > build-configure.log 2>&1 \
    || (cat build-configure.log; exit 1)
RUN /usr/bin/time -f "build wall=%e s user=%U s sys=%S s maxrss=%M KB" \
        -o build-time.txt cmake --build build --target abacus -j"$(nproc)" \
    && cat build-time.txt
RUN ./build/abacus --version
ENV PATH=/opt/abacus/build:$PATH
WORKDIR /tmp/abacus-fx
