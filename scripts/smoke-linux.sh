#!/bin/bash
# 리눅스에서 깨비가 실제로 창을 띄우고 PTY를 돌리는지 잰다(#1144). CI의 "리눅스 실행 시험" 작업이 부른다.
#   scripts/smoke-linux.sh            target/debug의 kkaebi·btctl을 쓴다(없으면 실패)
#   KK_BIN_DIR=target/release scripts/smoke-linux.sh
#   KK_OUT_DIR=폴더                   로그·창 그림을 남길 폴더(기본: ./smoke-linux-out)
#   KK_EXPECT_SYSTEM_FALLBACK=1       한글을 시스템 글꼴 대체로 찾아야 통과(CI는 목록에 없는 한글 글꼴만 깐다, #1149)
# 필요한 것: Xvfb, xwininfo(x11-utils), xwd(x11-apps). 있으면 ImageMagick으로 PNG도 만든다.
# HOME·XDG·TMPDIR는 모두 임시 폴더로 바꾼다(사용자 설정·소켓을 건드리지 않는다). 셸은 /bin/sh로 못 박는다.
# 단계마다 이름을 찍고, 실패하면 무엇이 왜 실패했는지와 앱 로그 끝을 보인다.
set -u

BIN_DIR=${KK_BIN_DIR:-target/debug}
OUT_DIR=${KK_OUT_DIR:-$PWD/smoke-linux-out}
BIN_DIR=$(cd "$BIN_DIR" 2>/dev/null && pwd) || { echo "실패: 실행 파일 폴더가 없다: ${KK_BIN_DIR:-target/debug}" >&2; exit 1; }
mkdir -p "$OUT_DIR"
OUT_DIR=$(cd "$OUT_DIR" && pwd)
KK=$BIN_DIR/kkaebi
CTL=$BIN_DIR/btctl

# 소켓 경로는 108바이트를 못 넘으므로 짧은 /tmp 아래에 둔다
ROOT=$(mktemp -d /tmp/kk-smoke.XXXXXX) || exit 1
APP_PID=
XVFB_PID=
STEP=0
LOG=$OUT_DIR/kkaebi.log

step() { STEP=$((STEP + 1)); echo "[$STEP] $*"; }

dump_log() {
  echo "----- 앱 로그 끝(전체는 $LOG) -----" >&2
  tail -n 60 "$LOG" >&2 2>/dev/null || true
  echo "-----" >&2
}

fail() {
  echo "실패 [$STEP]: $*" >&2
  dump_log
  exit 1
}

cleanup() {
  [ -n "$APP_PID" ] && kill "$APP_PID" 2>/dev/null
  [ -n "$XVFB_PID" ] && kill "$XVFB_PID" 2>/dev/null
  wait 2>/dev/null
  rm -rf "$ROOT"
}
trap cleanup EXIT

# --- 1. 준비 ---
step "필요한 것 확인"
for f in "$KK" "$CTL"; do
  [ -x "$f" ] || fail "실행 파일이 없다: $f (먼저 cargo build -p bt-app -p bt-ctl)"
done
for t in Xvfb xwininfo xwd; do
  command -v "$t" >/dev/null 2>&1 || fail "$t가 없다(apt: xvfb x11-utils x11-apps)"
done

mkdir -p "$ROOT/home" "$ROOT/config" "$ROOT/data" "$ROOT/cache" "$ROOT/tmp"
mkdir -m 700 "$ROOT/run"

# 사용자 환경이 결과를 바꾸지 않게 환경을 비워서 앱에 넘긴다
app_env() {
  env -i \
    PATH="$PATH" \
    HOME="$ROOT/home" \
    XDG_CONFIG_HOME="$ROOT/config" \
    XDG_DATA_HOME="$ROOT/data" \
    XDG_CACHE_HOME="$ROOT/cache" \
    XDG_RUNTIME_DIR="$ROOT/run" \
    TMPDIR="$ROOT/tmp" \
    DISPLAY="$DISPLAY" \
    SHELL=/bin/sh \
    LANG=C.UTF-8 \
    RUST_LOG="${RUST_LOG:-info}" \
    RUST_BACKTRACE=1 \
    LIBGL_ALWAYS_SOFTWARE=1 \
    "$@"
}

# --- 2. 화면 서버 ---
if [ -z "${DISPLAY:-}" ]; then
  step "Xvfb 시작(:77)"
  Xvfb :77 -screen 0 1280x800x24 -nolisten tcp >"$OUT_DIR/xvfb.log" 2>&1 &
  XVFB_PID=$!
  export DISPLAY=:77
  for _ in $(seq 1 50); do
    xwininfo -root >/dev/null 2>&1 && break
    kill -0 "$XVFB_PID" 2>/dev/null || { cat "$OUT_DIR/xvfb.log" >&2; fail "Xvfb가 죽었다"; }
    sleep 0.2
  done
  xwininfo -root >/dev/null 2>&1 || { cat "$OUT_DIR/xvfb.log" >&2; fail "Xvfb가 10초 안에 뜨지 않았다"; }
else
  step "있는 화면 서버를 쓴다: $DISPLAY"
fi

# --- 3. 앱 띄우기 ---
step "kkaebi 띄우기(SHELL=/bin/sh, Wayland 없이 X11)"
app_env "$KK" >"$LOG" 2>&1 &
APP_PID=$!

step "제어 소켓이 열릴 때까지 ping(최대 30초)"
up=0
for _ in $(seq 1 150); do
  kill -0 "$APP_PID" 2>/dev/null || { wait "$APP_PID"; fail "앱이 죽었다(종료 코드 $?). 창을 띄우지 못했을 수 있다"; }
  if app_env "$CTL" ping >"$OUT_DIR/ping.out" 2>&1; then up=1; break; fi
  sleep 0.2
done
[ "$up" = 1 ] || { cat "$OUT_DIR/ping.out" >&2; fail "btctl ping이 30초 안에 닿지 않았다"; }
echo "    ping: $(cat "$OUT_DIR/ping.out")"

step "소켓 폴더(0700)·소켓(0600) 권한"
SOCK_DIR=$(ls -d "$ROOT"/run/kkaebi-* 2>/dev/null | head -n 1)
[ -n "$SOCK_DIR" ] || fail "XDG_RUNTIME_DIR 아래에 kkaebi-<uid> 폴더가 없다: $(ls -la "$ROOT/run")"
[ "$(stat -c %a "$SOCK_DIR")" = 700 ] || fail "소켓 폴더 권한이 700이 아니다: $(stat -c %a "$SOCK_DIR")"
SOCK=$(ls "$SOCK_DIR"/*.sock 2>/dev/null | head -n 1)
[ -n "$SOCK" ] || fail "소켓 파일이 없다"
[ "$(stat -c %a "$SOCK")" = 600 ] || fail "소켓 권한이 600이 아니다: $(stat -c %a "$SOCK")"

step "탭 목록(list)에 탭이 하나 이상"
app_env "$CTL" list >"$OUT_DIR/list.out" 2>&1 || { cat "$OUT_DIR/list.out" >&2; fail "btctl list 실패"; }
[ -s "$OUT_DIR/list.out" ] || fail "탭이 하나도 없다"
cat "$OUT_DIR/list.out"

# --- 4. PTY: 보내고 읽기 ---
# 친 줄(echo)에는 토큰이 나뉘어 있고, 출력에만 합쳐진 글이 나오게 해서 에코와 출력을 가른다
step "ASCII 명령 보내기: 계산 결과(42)가 화면에 나오는지"
app_env "$CTL" send --enter 'echo KK-ASCII-$((20 + 22))-END' || fail "btctl send 실패"
app_env "$CTL" wait --timeout 15 -- 'KK-ASCII-42-END' >/dev/null || fail "15초 안에 셸 출력(KK-ASCII-42-END)이 나오지 않았다. 셸이 안 떴거나 PTY가 막힘"

step "한글·넓은 글자·이모지 보내기(PTY 바이트 왕복)"
WIDE='한글 漢字 😀 ABC'
app_env "$CTL" send --enter "printf 'KK-%s-END\\n' '$WIDE'" || fail "btctl send(한글) 실패"
app_env "$CTL" wait --timeout 15 -- "KK-$WIDE-END" >/dev/null || fail "15초 안에 \"KK-$WIDE-END\"가 나오지 않았다"

step "get-text로 화면 글 읽기"
app_env "$CTL" get-text >"$OUT_DIR/screen.txt" 2>&1 || fail "btctl get-text 실패"
grep -qF "KK-ASCII-42-END" "$OUT_DIR/screen.txt" || fail "get-text에 ASCII 출력이 없다. 읽은 글: $(head -c 400 "$OUT_DIR/screen.txt")"
grep -qF "KK-$WIDE-END" "$OUT_DIR/screen.txt" || fail "get-text에 한글·넓은 글자 출력이 없다(칸 폭·글 읽기 문제). 읽은 글: $(head -c 400 "$OUT_DIR/screen.txt")"

step "읽기 전용 ping 한 번 더(앱이 살아 있는지)"
kill -0 "$APP_PID" 2>/dev/null || fail "앱이 도중에 죽었다"

# --- 5. 창 ---
step "X 서버에 깨비 창이 있는지(WM_CLASS=kkaebi)"
xwininfo -root -tree >"$OUT_DIR/windows.txt" 2>&1
grep -qi 'kkaebi' "$OUT_DIR/windows.txt" || fail "창 목록에 kkaebi가 없다: $(cat "$OUT_DIR/windows.txt")"
grep -i 'kkaebi' "$OUT_DIR/windows.txt" | head -n 3

step "한글·한자를 그릴 글꼴이 있는지(+show-face, 없으면 화면에 네모로 그림). CI는 대체 글꼴 목록에 없는 한글 글꼴(fonts-unfonts-core)만 깔아 시스템 글꼴 대체(#1149)로 찾는지 본다"
app_env "$KK" +show-face --string '한漢' >"$OUT_DIR/show-face.txt" 2>&1 || true
cat "$OUT_DIR/show-face.txt"
grep -q 'U+D55C .* found in face' "$OUT_DIR/show-face.txt" || fail "한글(U+D55C)을 그릴 글꼴을 찾지 못함"
grep -q 'U+6F22 .* found in face' "$OUT_DIR/show-face.txt" || fail "한자(U+6F22)를 그릴 글꼴을 찾지 못함"
# 한글 글꼴을 깔지 않은 환경이면 위에서 이미 실패한다. 목록에 없는 글꼴만 깔린 환경(CI)에서는 시스템 대체로 찾았다고 나와야 한다
if [ "${KK_EXPECT_SYSTEM_FALLBACK:-0}" = 1 ]; then
  grep -q 'U+D55C .*(system fallback)' "$OUT_DIR/show-face.txt" || fail "한글(U+D55C)이 시스템 글꼴 대체로 찾아지지 않음(KK_EXPECT_SYSTEM_FALLBACK=1)"
fi

step "창 그림 남기기(xwd, 가능하면 PNG)"
sleep 1
xwd -root -silent -out "$OUT_DIR/screen.xwd" || fail "xwd 실패"
[ -s "$OUT_DIR/screen.xwd" ] || fail "창 그림이 비었다"
for conv in magick convert; do
  if command -v "$conv" >/dev/null 2>&1; then
    "$conv" "xwd:$OUT_DIR/screen.xwd" "$OUT_DIR/screen.png" 2>"$OUT_DIR/convert.log" \
      && echo "    PNG: $OUT_DIR/screen.png" || echo "    PNG 변환 실패(무시): $(cat "$OUT_DIR/convert.log")"
    break
  fi
done

step "렌더 길 로그(정보)"
grep -E 'GPU|CPU|surface|어댑터' "$LOG" | head -n 10 || true

# --- 6. 끝내기 ---
step "셸에 exit를 보내 앱이 끝나는지(마지막 창을 닫으면 끝남)"
app_env "$CTL" send --enter 'exit' || fail "btctl send(exit) 실패"
gone=0
for _ in $(seq 1 100); do
  kill -0 "$APP_PID" 2>/dev/null || { gone=1; break; }
  sleep 0.1
done
[ "$gone" = 1 ] || fail "exit 뒤 10초가 지나도 앱이 끝나지 않았다"
wait "$APP_PID" 2>/dev/null
APP_PID=

step "끝난 앱이 소켓을 치웠는지"
if ls "$SOCK_DIR"/*.sock >/dev/null 2>&1; then
  fail "앱이 끝났는데 소켓이 남았다: $(ls "$SOCK_DIR")"
fi

echo "리눅스 실행 시험 통과 ($STEP단계). 산출물: $OUT_DIR"
