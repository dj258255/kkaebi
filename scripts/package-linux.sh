#!/bin/bash
# 리눅스 묶음을 만든다(#1156): release 빌드 → dist/kkaebi-<판>-linux-x86_64.tar.gz와 .sha256.
# 같은 실행 파일로 .deb, .rpm, AppImage도 만든다(#1182). 모두 x86_64이고 파일마다 .sha256이 붙는다.
#   dist/kkaebi_<판>_amd64.deb            필요: dpkg-deb, dpkg(-S), objdump, ldconfig
#   dist/kkaebi-<판>-1.x86_64.rpm         필요: rpmbuild(apt의 rpm 패키지), objdump
#   dist/kkaebi-<판>-x86_64.AppImage      필요: curl, squashfs-tools. appimagetool과 런타임은 아래에 고정한 주소에서 받아 sha256이 맞을 때만 쓴다
# 실행에 필요한 자원(셸 통합·테마·글꼴)은 실행 파일 안에 들어 있어(ADR-123) 묶음에는 실행 파일, 데스크톱 파일, 아이콘, 라이선스, 설치 안내만 든다.
# tar.gz는 시스템에 설치하지 않는다(안내 assets/linux/INSTALL.txt).
#   scripts/package-linux.sh
#   KK_SKIP_BUILD=1 scripts/package-linux.sh    이미 만든 target/release의 kkaebi·btctl을 쓴다
#   KK_FORMATS="deb" scripts/package-linux.sh   tar.gz 말고 더 만들 것을 고른다(기본: deb rpm appimage, 빈 값이면 tar.gz만)
set -euo pipefail
cd "$(dirname "$0")/.."

[ "$(uname -s)" = Linux ] || { echo "리눅스에서만 돕니다(uname: $(uname -s))" >&2; exit 2; }
[ "$(uname -m)" = x86_64 ] || { echo "x86_64에서만 돕니다(uname -m: $(uname -m))" >&2; exit 2; }

VERSION=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["packages"][0]["version"])')
[ -n "$VERSION" ] || { echo "판을 읽지 못했습니다" >&2; exit 1; }
if [ "${KK_SKIP_BUILD:-0}" != 1 ]; then
  cargo build --release --locked -p bt-app -p bt-ctl
fi
for f in target/release/kkaebi target/release/btctl; do
  [ -x "$f" ] || { echo "실행 파일이 없습니다: $f" >&2; exit 1; }
done

FORMATS=${KK_FORMATS-deb rpm appimage}
want() { case " $FORMATS " in *" $1 "*) return 0 ;; *) return 1 ;; esac; }
need() { command -v "$1" >/dev/null 2>&1 || { echo "$1이 없습니다($2)" >&2; exit 1; }; }
write_sum() { (cd dist && sha256sum "$1" > "$1.sha256"); cat "dist/$1.sha256"; }

NAME="kkaebi-$VERSION-linux-x86_64"
STAGE="dist/$NAME"
rm -rf "$STAGE" "dist/$NAME.tar.gz" "dist/$NAME.tar.gz.sha256"
mkdir -p "$STAGE/bin" "$STAGE/share/applications" "$STAGE/share/icons/hicolor/512x512/apps" "$STAGE/licenses"
install -m 755 target/release/kkaebi target/release/btctl "$STAGE/bin/"
install -m 644 assets/linux/kkaebi.desktop "$STAGE/share/applications/"
install -m 644 assets/icon/kkaebi-512.png "$STAGE/share/icons/hicolor/512x512/apps/kkaebi.png"
install -m 644 LICENSE "$STAGE/LICENSE"
install -m 644 assets/linux/INSTALL.txt "$STAGE/README.txt"
# 실행 파일에 묶인 글꼴·테마의 라이선스
install -m 644 assets/fonts/JetBrainsMono-OFL.txt assets/fonts/SymbolsNerdFont-LICENSE.txt assets/themes-LICENSE.txt "$STAGE/licenses/"

# 같은 입력이면 같은 묶음이 나오게 이름 순서·소유자·시각을 고정한다
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime='2020-01-01 00:00:00 UTC' \
  -C dist -czf "dist/$NAME.tar.gz" "$NAME"
(cd dist && sha256sum "$NAME.tar.gz" > "$NAME.tar.gz.sha256")
rm -rf "$STAGE"
echo "dist/$NAME.tar.gz"
cat "dist/$NAME.tar.gz.sha256"

[ -n "${FORMATS// /}" ] || exit 0

# dpkg-deb·rpmbuild가 읽는 시각. 같은 입력이면 같은 묶음이 나오게 고정한다
export SOURCE_DATE_EPOCH=1577836800

# deb·rpm·AppImage가 함께 쓰는 설치 트리(usr/ 아래)
make_tree() {
  local root=$1
  rm -rf "$root"
  mkdir -p "$root/usr/bin" "$root/usr/share/applications" "$root/usr/share/icons/hicolor/512x512/apps" "$root/usr/share/doc/kkaebi/licenses"
  install -m 755 target/release/kkaebi target/release/btctl "$root/usr/bin/"
  install -m 644 assets/linux/kkaebi.desktop "$root/usr/share/applications/"
  install -m 644 assets/icon/kkaebi-512.png "$root/usr/share/icons/hicolor/512x512/apps/kkaebi.png"
  install -m 644 LICENSE "$root/usr/share/doc/kkaebi/LICENSE"
  install -m 644 assets/fonts/JetBrainsMono-OFL.txt assets/fonts/SymbolsNerdFont-LICENSE.txt assets/themes-LICENSE.txt "$root/usr/share/doc/kkaebi/licenses/"
}

# 실행 파일이 요구하는 glibc 최소 판(GLIBC_x.y 기호 중 가장 높은 것)과, 동적 링크 때 곧바로 필요한 공유 라이브러리(DT_NEEDED).
# 이 빌드 머신(ubuntu-24.04)의 glibc로 링크하므로 묶음은 그 판 이상의 배포판에서만 깔립니다.
# winit·xkbcommon·Vulkan 로더는 실행 중에 dlopen으로 불러 DT_NEEDED에 안 나옵니다. 창을 띄우려면 libxkbcommon이 꼭 있어야 하므로
# (assets/linux/INSTALL.txt) 이것만 필수로 더하고, X11·Wayland·Vulkan 쪽은 권장으로 둡니다.
need objdump "binutils"
GLIBC_MIN=$(objdump -T target/release/kkaebi target/release/btctl | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/GLIBC_//' | sort -uV | tail -n 1)
[ -n "$GLIBC_MIN" ] || { echo "glibc 요구 판을 읽지 못했습니다" >&2; exit 1; }
NEEDED=$(objdump -p target/release/kkaebi target/release/btctl | awk '$1=="NEEDED"{print $2}' | sort -u)
echo "glibc >= $GLIBC_MIN; DT_NEEDED: $(echo "$NEEDED" | tr '\n' ' ')"

if want deb; then
  need dpkg-deb "dpkg"; need dpkg "dpkg"; need ldconfig "libc-bin"
  # DT_NEEDED 라이브러리를 이 머신에 깔린 deb 패키지 이름으로 바꿔 Depends에 넣는다(libc6는 판 조건과 함께 따로 적는다)
  pkgs=""
  for so in $NEEDED; do
    path=$(ldconfig -p | awk -v s="$so" '$1==s && /x86-64/ {print $NF; exit}')
    [ -n "$path" ] || { echo "$so를 ldconfig에서 찾지 못했습니다" >&2; exit 1; }
    pkg=$(dpkg -S "$(readlink -f "$path")" | head -n 1 | sed 's/:.*//')
    [ -n "$pkg" ] || { echo "$path의 패키지를 찾지 못했습니다" >&2; exit 1; }
    pkgs="$pkgs$pkg
"
  done
  extra=$(printf '%s' "$pkgs" | grep -vx -e libc6 -e libxkbcommon0 | sort -u | sed 's/^/, /' | tr -d '\n' || true)
  DEB="kkaebi_${VERSION}_amd64.deb"
  D=$(mktemp -d)
  make_tree "$D/root"
  mkdir -p "$D/root/DEBIAN"
  size=$(du -sk "$D/root/usr" | cut -f1)
  cat > "$D/root/DEBIAN/control" <<EOF
Package: kkaebi
Version: $VERSION
Architecture: amd64
Maintainer: dj258255 <noreply@github.com>
Installed-Size: $size
Depends: libc6 (>= $GLIBC_MIN), libxkbcommon0$extra
Recommends: libvulkan1, mesa-vulkan-drivers, libx11-6, libxcb1, libxkbcommon-x11-0, libxcursor1, libxi6, libxrandr2, libwayland-client0
Section: x11
Priority: optional
Homepage: https://github.com/dj258255/kkaebi
Description: Kkaebi, a terminal emulator
 Ghostty-like terminal emulator written in Rust. The shell integration,
 themes and fonts are built into the executable. Also installs btctl, the
 control socket client.
EOF
  rm -f "dist/$DEB" "dist/$DEB.sha256"
  dpkg-deb --root-owner-group -Zxz --build "$D/root" "dist/$DEB" >/dev/null
  rm -rf "$D"
  dpkg-deb --info "dist/$DEB"
  write_sum "$DEB"
fi

if want rpm; then
  need rpmbuild "apt: rpm"
  RPM="kkaebi-${VERSION}-1.x86_64.rpm"
  D=$(mktemp -d)
  make_tree "$D/root"
  # DT_NEEDED와 glibc 요구 판을 rpm 요구 형식(이름()(64bit))으로 적는다. rpmbuild의 자동 의존성 찾기는 끈다
  {
    cat <<EOF
Name: kkaebi
Version: $VERSION
Release: 1
Summary: Kkaebi, a terminal emulator
License: MIT
URL: https://github.com/dj258255/kkaebi
AutoReqProv: no
Requires: libc.so.6(GLIBC_$GLIBC_MIN)(64bit)
Requires: libxkbcommon.so.0()(64bit)
Recommends: vulkan-loader, mesa-vulkan-drivers, libX11, libxcb, libxkbcommon-x11, libXcursor, libXi, libXrandr, libwayland-client
EOF
    for so in $NEEDED; do printf 'Requires: %s()(64bit)\n' "$so"; done
    cat <<EOF

%description
Ghostty-like terminal emulator written in Rust. The shell integration,
themes and fonts are built into the executable. Also installs btctl, the
control socket client.

%global debug_package %{nil}
%global __os_install_post %{nil}
%define _build_id_links none
%define _binary_payload w6.xzdio
%define use_source_date_epoch_as_buildtime 1
%define clamp_mtime_to_source_date_epoch 1
%define _buildhost kkaebi

%install
mkdir -p %{buildroot}
cp -a $D/root/usr %{buildroot}/usr

%files
%defattr(-,root,root,-)
/usr/bin/kkaebi
/usr/bin/btctl
/usr/share/applications/kkaebi.desktop
/usr/share/icons/hicolor/512x512/apps/kkaebi.png
%license /usr/share/doc/kkaebi/LICENSE
/usr/share/doc/kkaebi/licenses
EOF
  } > "$D/kkaebi.spec"
  rm -f "dist/$RPM" "dist/$RPM.sha256"
  rpmbuild -bb --quiet --define "_topdir $D/top" --define "_rpmdir $D/out" "$D/kkaebi.spec"
  cp "$D/out/x86_64/$RPM" "dist/$RPM"
  rm -rf "$D"
  rpm -qpR "dist/$RPM"
  write_sum "$RPM"
fi

if want appimage; then
  # appimagetool과 런타임은 GitHub 릴리스의 태그 주소와 sha256을 함께 고정한다. 올릴 때는 주소와 해시를 같이 바꾼다
  AIT_URL=https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage
  AIT_SHA=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
  RT_URL=https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
  RT_SHA=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
  need curl "curl"; need mksquashfs "apt: squashfs-tools"
  TOOLS=target/appimage-tools
  mkdir -p "$TOOLS"
  fetch() { # 주소 sha256 저장할-파일
    if ! { [ -f "$3" ] && [ "$(sha256sum "$3" | cut -d' ' -f1)" = "$2" ]; }; then
      curl -fsSL --retry 3 -o "$3.part" "$1"
      [ "$(sha256sum "$3.part" | cut -d' ' -f1)" = "$2" ] || { echo "$1의 sha256이 고정한 값과 다릅니다" >&2; rm -f "$3.part"; exit 1; }
      mv "$3.part" "$3"
    fi
  }
  fetch "$AIT_URL" "$AIT_SHA" "$TOOLS/appimagetool"
  fetch "$RT_URL" "$RT_SHA" "$TOOLS/runtime-x86_64"
  chmod +x "$TOOLS/appimagetool"
  APPIMAGE="kkaebi-${VERSION}-x86_64.AppImage"
  D=$(mktemp -d)
  A="$D/kkaebi.AppDir"
  make_tree "$A"
  rm -rf "$A/usr/share/doc"
  mkdir -p "$A/usr/share/licenses/kkaebi"
  install -m 644 LICENSE assets/fonts/JetBrainsMono-OFL.txt assets/fonts/SymbolsNerdFont-LICENSE.txt assets/themes-LICENSE.txt "$A/usr/share/licenses/kkaebi/"
  # AppImage 안에서는 PATH에 kkaebi가 없으므로 TryExec를 뺀다
  grep -v '^TryExec=' assets/linux/kkaebi.desktop > "$A/kkaebi.desktop"
  cp "$A/kkaebi.desktop" "$A/usr/share/applications/kkaebi.desktop"
  install -m 644 assets/icon/kkaebi-512.png "$A/kkaebi.png"
  cp "$A/kkaebi.png" "$A/.DirIcon"
  cat > "$A/AppRun" <<'EOF'
#!/bin/sh
HERE=$(dirname "$(readlink -f "$0")")
export PATH="$HERE/usr/bin:$PATH"
exec "$HERE/usr/bin/kkaebi" "$@"
EOF
  chmod 755 "$A/AppRun"
  rm -f "dist/$APPIMAGE" "dist/$APPIMAGE.sha256"
  # 러너에는 FUSE가 없을 수 있어 appimagetool도 풀어서 돌린다
  ARCH=x86_64 "$TOOLS/appimagetool" --appimage-extract-and-run --no-appstream --runtime-file "$TOOLS/runtime-x86_64" "$A" "dist/$APPIMAGE"
  chmod 755 "dist/$APPIMAGE"
  rm -rf "$D"
  write_sum "$APPIMAGE"
fi
