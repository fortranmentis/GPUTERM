<div align="center">

# GpuTerm

**GPU 서버를 위한 올인원 SSH/SFTP 데스크톱 클라이언트.**

터미널, 파일 전송, 그리고 CPU · RAM · 디스크 · GPU(NVIDIA / AMD / Intel / Apple Silicon) 실시간 모니터링 — 하나의 네이티브 창에서.

[![Release](https://img.shields.io/github/v/release/fortranmentis/GPUTERM?include_prereleases&label=release&color=2ea44f&cacheSeconds=3600&r=1.3.1)](https://github.com/fortranmentis/GPUTERM/releases)
[![Release Build](https://github.com/fortranmentis/GPUTERM/actions/workflows/release.yml/badge.svg)](https://github.com/fortranmentis/GPUTERM/actions/workflows/release.yml)
[![Downloads](https://img.shields.io/github/downloads/fortranmentis/GPUTERM/total?color=8b5cf6&cacheSeconds=3600&r=1.3.1)](https://github.com/fortranmentis/GPUTERM/releases)
[![License: PolyForm Noncommercial](https://img.shields.io/badge/license-PolyForm%20Noncommercial%201.0.0-blue)](./LICENSE)
[![Built with Tauri](https://img.shields.io/badge/Tauri-2-FFC131?logo=tauri&logoColor=white)](https://tauri.app)
[![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=white)](https://react.dev)
[![Rust](https://img.shields.io/badge/Rust-stable-DEA584?logo=rust&logoColor=white)](https://www.rust-lang.org)

[웹사이트](https://fortranmentis.github.io/GPUTERM/ko/) · [English](./README.md) · [한국어](./README.ko.md)

<img src="docs/screenshots/main.png" alt="GpuTerm 메인 창: 점프 호스트를 지원하는 세션 사이드바, SSH 터미널, SFTP 브라우저, 텔레메트리 바" width="850" />

</div>

---

원격 GPU 서버에서 작업하다 보면 SSH 클라이언트, SFTP 도구, 그리고 `watch nvidia-smi`를 띄워둔 터미널까지 세 개의 창을 오가게 됩니다. **GpuTerm은 이 셋을 하나로 합쳤습니다.** 한 번 접속하면 xterm.js 터미널, 드래그 앤 드롭 SFTP 브라우저, 그리고 CPU·메모리·디스크·로그인 사용자·GPU(NVIDIA·AMD·Intel·Apple Silicon, Linux/macOS/Windows 모두)를 폴링하는 실시간 텔레메트리 바가 함께 열립니다. 모니터링은 별도 SSH 채널로 동작하므로 셸 작업을 방해하지 않습니다.

서버에 닿는 것이 거의 없습니다: 모든 지표는 표준 명령(`nvidia-smi`, `/proc`, `sysctl`, PowerShell CIM 등)을 SSH로 1회씩 실행해 수집하며, 핵심 지표에는 root/관리자 권한도 필요 없습니다. [예외 세 가지](#faq)는 크기가 큰 Windows 수집기 스크립트, 선택 기능인 Claude status line 헬퍼, 그리고 원격 명령을 아예 실행하지 않는 LLM 런타임 모니터링입니다.

> **상태:** 정식 릴리즈 — 현재 패치는 **1.4.3**입니다. [최신 정식 릴리즈](https://github.com/fortranmentis/GPUTERM/releases/latest)에서 Windows·macOS·Linux 설치 파일을 받거나 아래 안내에 따라 소스 빌드할 수 있습니다. 정식 버전 표시는 Apple 공증이나 Windows 신뢰 게시자 서명을 뜻하지 않습니다. 배포 안내의 제한을 확인해 주세요.

## 목차

- [주요 기능](#주요-기능)
- [모니터링 지원 범위](#모니터링-지원-범위)
- [설치](#설치)
- [사용법](#사용법)
- [아키텍처](#아키텍처)
- [개발](#개발)
- [FAQ](#faq)
- [문제 해결](#문제-해결)
- [로드맵 / 알려진 제한](#로드맵--알려진-제한)
- [라이선스](#라이선스)

## 주요 기능

### 🖥️ SSH 터미널
- [xterm.js](https://xtermjs.org)와 Rust [`ssh2`](https://crates.io/crates/ssh2) 기반의 완전한 PTY 터미널
- **다중 세션 동시 접속** — 세션마다 터미널·스크롤백·SFTP 경로를 독립적으로 유지하며, 사이드바에서 연결된 프로필을 클릭하면 전환
- **최대 4개의 유연한 터미널 셀** — 새 셸이나 다른 저장 세션을 포커스된 창의 왼쪽·오른쪽·위·아래에 배치하고, 초기 분할 비율을 고른 뒤 구분선을 드래그해 중첩 레이아웃 크기 조절
- **접을 수 있는 호스트 선택창** — 사이드바를 닫아 작업 공간을 넓히고 왼쪽 상단 버튼으로 다시 열 수 있음; 전체 프로필 입력란은 **New**와 저장 프로필 수정(연필 버튼)에서 표시되고, 그 밖의 저장 세션은 접속 시 자격 증명만 입력
- **ProxyJump** — 저장된 프로필을 점프 호스트(bastion)로 지정해 경유 접속 (경유 구간마다 키 종류별 호스트 키 검증)
- **OpenSSH 설정 가져오기** — `~/.ssh/config`의 `Host`, `Hostname`, `User`, `Port`, `IdentityFile`, `ProxyJump`, 포워딩 규칙을 미리 확인하고, 충돌을 조용히 덮어쓰지 않은 채 선택한 프로필만 가져옵니다
- **내장 포트 포워딩** — 로컬(`-L`), 원격(`-R`), SOCKS5 동적(`-D`) 규칙을 저장하거나 즉시 시작하고 프로필 패널에서 상태와 전송 바이트를 확인합니다
- **네이티브 로컬 터미널** — SSH 없이 현재 컴퓨터의 셸을 열고 동일한 터미널 분할과 모니터링 UI 사용
- 비밀번호, 개인키(패스프레이즈 포함), SSH 에이전트, keyboard-interactive, GpuTerm 관리 키 인증 지원 — 일회용 코드(Google Authenticator, Duo)와 PAM 비밀번호 질문은 대화상자로 묻고, Jump host마다 따로 묻습니다
- UTF-8 안전 스트리밍 — 청크 경계에 걸린 멀티바이트 문자(한글, 日本語, 이모지)가 깨지지 않음
- **한글 입력 정상 동작** — WebKit 계열 웹뷰의 자모 분리 버그를 네이티브 터미널과 같은 백스페이스-재작성 방식으로 해결해, 터미널에서 한글 IME 조합이 올바르게 처리됩니다
- **스크롤백 검색** — `Ctrl`/`Cmd`+`F`로 패인 안에 검색 바가 열리고 일치 개수를 표시합니다. `Enter`/`Shift`+`Enter`로 이동, `Escape`로 셸에 포커스 복귀
- **저장 명령 스니펫** — 전체 또는 특정 호스트 전용 명령을 터미널 툴바에 저장하며, 셸이 지원할 때 여러 줄 명령을 bracketed paste로 전송합니다
- **터미널 테마·폰트·단축키** — 5개 테마, 데스크톱 고정폭 폰트, 저장되는 8–28 px 글자 크기를 선택하고 설정 팝오버에서 플랫폼별 분할·창 이동·검색·지우기·확대 단축키를 확인합니다
- **끊김이 보이고 복구됩니다** — 셸이나 채널이 종료된 패인은 입력을 조용히 거부하는 대신 백엔드가 보고한 사유와 **Reconnect** 버튼을 표시
- **슬립·네트워크 손실 후 자동 복구** — 예기치 않은 연결 종료는 온라인 복귀, 창 포커스, 중단된 heartbeat 복귀 시 제한된 백오프로 재시도하며 인증·호스트 키 오류는 검토할 수 있도록 중단합니다. 15초 동안 쉬고 있는 연결과 컴퓨터가 깨어난 직후에는 서버 응답을 확인합니다. 응답 확인을 지원하는 서버는 최대 8초 동안 기다리며, 초기 확인에 응답하지 않는 서버는 keepalive 방식으로 전환합니다
- MOTD를 포함한 접속 초기 출력을 버퍼링 후 재생 — 연결 타이밍에 유실되지 않음
- 연속 입력 직렬화와 완전한 SSH/TCP 비차단 전송으로 동시 키 입력·조합키·키 반복 중에도 터미널 읽기와 충돌 없이 반응
- 터미널 쓰기는 libssh2의 수신 데이터 flush 경로를 사용하지 않으며, 쓰기·원격 PTY 크기 조절·SSH keepalive는 패킷 끼어들기 없이 비차단 작업을 재시도
- IPv4·IPv6 리터럴을 허용하고 해석된 모든 주소에 제한시간을 두고 차례로 연결하며, ProxyJump 터널에서도 원격 PTY 크기와 SSH keepalive를 동기화

### 📁 SFTP 브라우저
- **체크박스 다중 선택** — 행별 체크박스와 일부 선택 상태를 표시하는 헤더 전체 선택, 정렬된 표시 순서의 Shift+클릭 범위 선택, 포커스된 패널의 Ctrl/Cmd+A를 지원합니다. 업로드·다운로드·삭제 버튼에는 선택 개수 `(N)`이 표시됩니다
- 원격/로컬 패널 사이 구분선을 드래그해 세로 비율 조절
- **원격 열 정렬** — 이름·종류·용량·수정일 헤더를 클릭해 정렬하고 다시 클릭해 방향 전환; 폴더는 항상 먼저, 메타데이터가 없는 항목은 마지막에 유지
- **십진 파일 용량** — 원격/로컬 목록과 전송 진행률을 SI 기준 `B / KB / MB / GB / TB`로 일관되게 표시
- 드래그 앤 드롭으로 **파일과 전체 폴더 트리**를 업로드·다운로드하고 폴더 전체 진행률 및 취소 지원
- **네이티브 데스크톱 드롭 및 붙여넣기 업로드** — Explorer, Finder, Nautilus 밖에서 파일/폴더를 끌어오거나 URI 목록 항목을 원격 패널에 붙여넣기
- 1 MiB 청크 스트리밍 전송, 진행률 큐, **항목별 전송 취소**
- 업로드는 고유한 원격 `.gputerm-part` 파일에 쓴 뒤 완료 시에만 이름을 바꿔, 취소·전송 실패 중에도 기존 대상 파일을 보존합니다
- 다운로드 파일은 임시 파일에 쓴 뒤 원자적으로 교체 — 불완전한 파일이 노출되지 않음
- 원격 이름 변경·드래그 이동, Replace / Keep existing / Skip 폴더 병합 선택, 삭제, Open 옆 상황별 폴더 생성 버튼, OS 네이티브 폴더 선택기
- 터미널/SFTP 창 사이 너비 조절 스플리터 (재시작 후에도 유지)
- **접을 수 있는 SFTP 창** — 방향성 패널 버튼으로 닫고 오른쪽 상단에서 복원; 닫으면 터미널이 남은 가로 공간으로 즉시 확장

### 📊 실시간 텔레메트리
- 하단 상태바에서 CPU, RAM, 디스크, 로그인 사용자, GPU를 1~10초 주기로 폴링 — **로컬 및 원격 Linux·macOS·Windows 지원**
- **접을 수 있는 모니터링 바** — 독립적으로 닫고 오른쪽 하단에서 복원할 수 있으며, 표시 상태를 재실행 후에도 유지
- **NVIDIA·AMD·Intel·Apple Silicon** GPU를 호스트별로 자동 감지하며, 카드마다 벤더 태그 표시
- **내장 + 외장 하이브리드 구성도 두 GPU 모두 표시** — Linux는 벤더 도구에 DRM/sysfs 어댑터 탐색을 보완하고, Windows는 DirectX LUID로 카운터를 정확히 귀속하며 WDDM 활동 카운터가 아직 없는 유휴 GPU도 유지합니다
- **AGY·Codex·Claude Code용 AI DASH** — 하단 카드에서 사용 가능한 5시간·주간 잔여량을 초소형 게이지로 한 번에 보여주고, 상세창에는 컨텍스트·토큰과 각 CLI의 전체 자식 프로세스 트리를 합산한 CPU/RAM을 유지합니다. AGY는 `/usage` 막대 옆의 정밀 퍼센트를 사용하고 그룹별 모델 목록과 최근 24시간 추이를 표시합니다
- **플랫폼별 로컬 AI 잔여량 보강** — macOS Claude는 Python 없이 기본 `osascript`를 사용하고, Windows Codex/AGY는 실행 중인 native 경로와 npm `.cmd` shim을 지원하며, Windows Claude는 User Profile 경로를 일관되게 사용
- **CPU·DIMM·드라이브 온도** — 호스트가 실제로 노출하는 경우에만 표시합니다. Linux는 hwmon(`coretemp`/`k10temp`/`zenpower`로 CPU 다이, `jc42`/`spd5118`로 DDR3~DDR5 DIMM, `nvme`/`drivetemp`로 드라이브)을 읽고, Windows는 ACPI thermal zone과 SMART 드라이브 온도를 읽습니다. 임계값은 클래스별로 다르며(Zen 4 CPU의 88 °C는 정상, NVMe의 72 °C는 아님), 센서가 노출하는 `tempN_max`/`tempN_crit`이 내장 상수보다 우선합니다
- **온도를 읽을 수 없는 호스트는 그 사실과 이유를 함께 표시** — WSL2·컨테이너·대부분의 VM은 센서를 통과시키지 않고, macOS는 root 없이 아무 온도도 노출하지 않습니다. 이런 항목은 오해를 부르는 `0` 대신 상세 팝오버에서 어떤 드라이버·인터페이스가 없는지 이름을 밝히고, 하단 카드에서는 온도 표시 자체를 생략합니다
- **카드 내부 DISK 경로 표시** — 긴 마운트 경로는 사용률을 가리지 않고 말줄임되며 전체 경로는 hover로 확인
- 각 섹션을 클릭하면 표가 창 크기에 맞춰 확장되는 **드래그·크기 조절 가능 상세 팝오버**: 코어별 CPU 사용률, 상위 프로세스, GPU별 VRAM/전력/온도, CPU·DIMM·드라이브 센서별 온도 게이지, 전체 마운트 목록
- **상세창을 별도 OS 창으로 분리** 가능 — 독립적으로 갱신되고 세션이 끊기면 함께 닫힘
- **사용률 기록** — CPU, 메모리, 가장 많이 찬 디스크, GPU별 사용률·VRAM·온도·전력을 최근 1시간 동안 5초 단위로 보관합니다. 팝오버는 최근 15분 추이를, 분리한 창은 15분/1시간 전환을 보여 줍니다
- **경고와 알림** — 모니터링 바의 종 버튼에서 GPU 온도, VRAM, 메모리, 디스크(마운트별), 메모리를 잡은 채 쉬는 GPU, LLM 런타임의 critical 전환에 대한 기준을 정합니다. 기준을 넘은 상태가 정한 시간 동안 이어져야 경고하고, 더 낮은 값 아래로 내려가야 해제되며, 한 번만 알립니다(시스템 알림, 또는 GpuTerm이 앞에 있을 때는 앱 안 메시지)
- **프로세스 종료** — CPU·메모리·GPU 프로세스 표에서 소유자와 명령을 확인한 뒤 프로세스를 종료합니다. 신호를 보내기 직전에 같은 PID가 여전히 같은 프로세스인지 다시 확인하고, 계속 실행되면 강제 종료를 제안하며, `sudo`는 쓰지 않습니다
- 원격 텔레메트리는 전용 SSH 연결에서 자동 재연결하고, 로컬 텔레메트리는 SSH 없이 호스트에서 수집기를 직접 실행
- **조용한 Windows 로컬 모니터링** — PowerShell 수집기를 콘솔 창 없이 실행하고 UTF-8 텍스트로 출력해 한글 장치명·볼륨명도 안정적으로 파싱
- GPU가 전혀 없는 서버에서는 시스템 지표만 표시하며 정상 동작

### 📂 디스크 안의 폴더별 용량

- 디스크 상세 팝오버에서 마운트를 클릭하면 바로 아래 폴더를 큰 순서로 봅니다. 폴더를 클릭해 내려가거나 경로 표시로 돌아오고, 지원되는 화면에서는 현재 위치를 SFTP로 열 수 있습니다. 분리한 디스크 창에서도 탐색합니다.
- 주기적 텔레메트리가 아닌 **요청 시 검사**입니다. 검사 중에는 **Cancel**을 누를 수 있으며, 이미 시작한 수집 프로세스는 제한 시간까지 실행될 수 있습니다. 결과는 세션·폴더별로 최대 100개를 5분간 메모리에 보관하며, **Rescan**으로 즉시 갱신할 수 있습니다.
- Linux/macOS SSH 호스트와 로컬 Linux/macOS 터미널에서 `du -x -k -d 1`을 낮은 CPU 우선순위로 실행하며, 가능하면 `ionice`로 유휴 I/O 우선순위도 적용합니다. sudo는 쓰지 않고 원격 검사는 별도 SSH 연결을 이용합니다. 세션당 검사는 하나만 실행하며 Windows 폴더 용량은 아직 지원하지 않습니다.
- `timeout` 또는 Perl이 있으면 호스트에서 25초 제한을 적용하고, 전체 명령에는 35초 예산을 둡니다. 중단된 검사는 하한값으로 표시하며 권한 오류, 생략된 작은 폴더(상위 200개 표시), 알 수 없는 합계를 안내합니다. 논리적 파일 크기가 아닌 할당된 디스크 사용량이고 다른 파일시스템은 순회하지 않습니다. 매우 큰 트리, 특수한 파일명, 검사 중 파일 변경은 정확도에 영향을 줄 수 있습니다.

### 📦 컨테이너·SQL 모니터링

- **Containers**는 System이 포함된 모니터링 모드에서 연결된 원격 Linux 호스트의 Docker·Podman·nerdctl·kubectl·k3s·microk8s가 감지되면 나타납니다. PATH의 첫 번째 런타임과 Kubernetes 클라이언트로 컨테이너 CPU·메모리, 노드·디플로이먼트·파드 상태를 읽습니다.
- 컨테이너 시작·재시작·중지·강제 종료와 디플로이먼트 롤아웃 재시작은 확인 창을 거칩니다. SSH 사용자의 소켓 권한과 kubeconfig/RBAC로 실행하며 sudo를 추가하지 않습니다. 파드는 최대 300개를 표시하고 도구가 없으면 카드를 숨깁니다.
- **SQL**은 접속한 Linux/macOS SSH 서버의 `psql` 또는 `mysql`/`mariadb`를 통해 PostgreSQL·MySQL/MariaDB를 읽습니다. SSH 프로필과 서버에서 보이는 DB 주소로 등록합니다. 연결 수·커밋/쿼리 처리율·락 대기·최장 쿼리·캐시 적중·복제 지연은 DB 종류와 권한에 따라 다릅니다. 조회 가능한 항목은 10초마다 읽으며 업무 쿼리 실행이나 DB 설정 변경은 하지 않습니다.
- DB 비밀번호는 로컬 암호화 금고에 보관합니다. 한 줄 비밀번호를 표준 입력으로 받아 권한 0600의 임시 `PGPASSFILE`·클라이언트 옵션 파일에 쓰고 종료 시 정리합니다. 명령 인자나 환경변수 값에는 넣지 않으며 강제 종료 시 임시 파일 정리가 남을 수 있습니다.
- `/etc/os-release`(없으면 `/usr/lib/os-release`)를 읽어 Fedora·openSUSE·Arch·Gentoo 등의 이름을 상태바와 분리 창 제목에 표시합니다. utmp를 읽을 수 없으면 `loginctl`을 사용할 수 있는 경우 로그인 사용자를 수집합니다. 이는 모니터링 대상 서버 지원이며 설치 파일은 기존 EXE·Apple Silicon DMG·DEB입니다.

### 🌐 원격 웹 서비스

- 세션 사이드바의 **Web services**에서 연결된 SSH 호스트의 TensorBoard, Jupyter, MLflow, Ray Dashboard, Streamlit, Gradio, code-server를 찾습니다. Linux는 `ss`(`/proc/net/tcp` 대체 경로 포함), macOS는 `lsof`, Windows는 PowerShell 연결·프로세스 정보를 이용합니다. Linux에서는 접근 가능한 Docker 컨테이너 최대 50개의 노출 TCP 포트도 검사합니다.
- 연결된 모든 원격 호스트를 20초마다 검사합니다. 최초 검사 이후 새로 감지된 알려진 서비스는 **Open** 알림을 표시할 수 있으며, **Notify when one starts**로 기기별 알림을 설정합니다. 미분류 포트는 **Other listening ports**에 표시하고 알림은 띄우지 않습니다.
- **Open**은 로컬 루프백에만 바인딩된 임시 SSH 포워드를 만들거나 재사용합니다. 같은 로컬 포트를 우선 사용하고 불가능하면 빈 포트를 선택합니다. 핀 버튼은 다음 연결에 사용할 포워드를 저장하며 Jupyter 로그인 토큰은 저장하지 않습니다. 런타임 파일에서 토큰을 읽을 수 있으면 해당 base URL로 함께 전달합니다.
- 줄바꿈된 URL을 포함한 터미널 HTTP(S) 링크를 **Cmd/Ctrl+클릭**하면 기본 브라우저로 엽니다. localhost·와일드카드 주소·SSH 호스트 자체 이름으로 된 일반 HTTP 링크는 SSH 포워드를 사용하며, HTTPS 등 나머지 링크는 원래 주소로 엽니다.
- 탐지는 권한, 런타임 경로, 프로세스 소유권, Docker 네트워크 및 포트 기반 분류에 영향을 받습니다. 컨테이너 노출 포트나 미분류 포트가 정상 HTTP 서비스를 보장하지 않으며 별도 로그인이 필요할 수 있습니다. 로컬 터미널 자동 탐지는 제공하지 않고, 원격 에이전트 설치나 서버 시작도 하지 않습니다.
- MCP 클라이언트는 읽기 전용 `list_web_services`를 사용할 수 있습니다. 반환 경로에서는 Jupyter 로그인 토큰을 제외하며, 앱의 브라우저 열기에서는 사용 가능한 토큰을 유지합니다. 인증정보가 포함될 수 있는 MLflow backend/artifact 접속 URI는 UI와 MCP 메타데이터에서 모두 제외합니다.

### 🤖 LLM 런타임 모니터링
- **Ollama, vLLM, SGLang, Hugging Face TGI, llama.cpp, OpenAI 호환 서버, NVIDIA Triton**을 URL로 여러 개 등록합니다. SSH 세션과 무관하게 폴링하므로 터미널을 연결하지 않아도 카드가 동작합니다
- **직접 접속 또는 SSH 터널** — 인스턴스의 *Reach through*로 저장된 SSH 프로필을 고르면 주소가 그 호스트에서 해석되므로, 자기 `127.0.0.1`에만 붙은 런타임도 네트워크에 아무것도 노출하지 않고 모니터링됩니다
- **읽기 전용.** 각 어댑터의 상태·카탈로그·지표·통계 엔드포인트만 호출하며 추론 요청, 모델 다운로드·삭제, 서버 재시작은 하지 않습니다
- **Ollama** — 실행 중·설치된 모델, 모델 크기, VRAM 상주 크기와 비율, 비VRAM 상주 추정량, 설정된 최대 컨텍스트, 메모리 유지 잔여시간
- **vLLM** — 처리 중·대기·스왑 요청, 서버 전체 KV 캐시 사용률과 잔여율, Prefix 캐시 적중률, 입력·출력 토큰 처리율, 요청 처리율, Preemption, Prometheus histogram bucket에서 보간한 TTFT·지연·대기시간 백분위
- **기타 서빙 엔진** — SGLang·TGI·llama.cpp는 각 엔드포인트가 공개하는 상태·모델·대기열/캐시/토큰·지연 지표를, Triton은 readiness와 모델별 추론 통계를, 일반 OpenAI 호환 서버는 모델 카탈로그와 연결 상태를 표시합니다
- **값을 지어내지 않습니다.** 해당 버전이 노출하지 않는 지표는 *지원하지 않음*, 아직 읽지 못한 값은 `—`로 표시하며 어느 쪽도 `0`으로 표시하지 않습니다
- **Counter 초기화 처리** — Counter가 감소하면 그 구간 처리율을 null로 두고 "서버 재시작 가능성" 이벤트를 남기며, 음수 처리율을 만들지 않습니다
- API 키는 암호화된 `credentials.enc` 보안 저장소에만 저장합니다. 웹뷰로 반환하지 않고 `llm_instances.json`에도 기록하지 않으며 오류 메시지에서도 마스킹합니다
- 인스턴스별 수집 주기·타임아웃, 활성화 토글, 저장하지 않는 연결 테스트, 연속 실패 시 백오프, 메모리에만 두는 추이 그래프(최근 15분/1시간 전환)

### 🔌 AI 도우미(MCP)와 앱 내 업데이트
- **내장 MCP 서버** — 사이드바 맨 아래 **MCP**를 켜면 Claude Code, Claude Desktop, Codex, Cursor가 연결된 호스트를 조회할 수 있습니다: 실시간 텔레메트리, 최근 1시간 기록, 여러 호스트의 빈 GPU, GPU·상위 프로세스, 컨테이너, tmux 세션, 디렉터리 목록, LLM 런타임, 켜져 있는 알림. [AI 도우미용 MCP 서버](#ai-도우미용-mcp-서버) 참고
- **동작은 승인한 경우에만** — **Allow actions**를 켜면 `run_command`, `read_file`, `kill_process`마다 GpuTerm에 확인 창이 뜹니다(기본은 거부). 루프백 전용, 실행마다 새 토큰, 호스트별 숨기기, 감사 로그
- **앱 내 업데이트** — GitHub에 새 릴리스가 있으면 알려 주고, **Update**를 누르면 서명된 업데이트 번들로 설치합니다. [업데이트](#업데이트) 참고

### 🛠️ 1.4.3 모니터링 유지보수

- 시스템 모니터링의 명령 실행, Linux/Unix 수집기, 공통 타입, 실행 흐름과 테스트를 `src-tauri/src/ssh/system_monitor/` 아래로 분리했습니다. 호스트 설정이나 지원 플랫폼은 바뀌지 않습니다.
- AI DASH의 잔여량·상태줄 설정 화면과 CPU·메모리·GPU·디스크 상세 팝오버의 회귀 테스트를 추가했습니다.

### 🛠️ 1.4.2 성능·안정성 개선

- Linux·macOS 텔레메트리는 수집 명령을 묶어서 실행하고 연결별로 고정 호스트 정보를 캐시합니다. 터미널 출력은 묶어서 UI에 전달하고, SFTP 창을 닫아도 전송 진행 상태가 유지됩니다.
- 터미널 검색은 활성 분할 창에만 적용됩니다. 한글처럼 폭이 넓은 문자가 앞에 있어도 터미널 링크 위치가 맞습니다. SFTP 로컬 탐색은 디렉터리 심볼릭 링크를 따라가며, 검사할 수 없는 항목이 있어도 전체 목록을 표시할 수 있습니다.

### 🛠️ 1.4.1 안정성·접근 제어 보강

- MCP의 호스트 숨김 설정을 해당 호스트와 연결된 LLM 런타임·활성 알림에도 적용합니다. 승인된 동작은 실행 전에 설정을 다시 확인하고 MCP/동작 비활성화 시 대기 중 승인을 취소합니다. SSH 프로필과 연결되지 않은 직접 URL LLM 항목은 계속 보입니다.
- MCP 명령은 별도 SSH 연결에서 stdout/stderr를 함께 읽으며, 로컬 수집기도 두 파이프를 동시에 읽어 버퍼 정체를 방지합니다. 파일 읽기는 일반 파일이 아닌 대상을 거부하고 감사 로그 인자 크기를 제한합니다.
- SFTP 앱 밖 드래그용 복사본은 앱 설정 폴더의 `drag-out` 하위에 저장하고 Unix에서는 폴더 0700·파일 0600 권한을 적용합니다. 시작·내보내기 준비·종료 시 24시간이 지난 항목을 정리 시도합니다. 복사본은 암호화 금고가 아닌 평문 파일이며, Windows는 Unix 모드 대신 OS·계정 폴더 권한을 따릅니다.
- 로컬 다운로드와 금고 파일 교체에는 Windows를 포함한 플랫폼별 원자적 교체를 사용합니다. 폴더 덮어쓰기 전송에서 불필요한 원격 파일 검사를 줄이고 다운로드 폴더 경로 요소를 정리합니다. 원격 덮어쓰기는 SFTP 서버의 rename 지원에 따라 비원자적 대체 동작이 필요할 수 있습니다.
- 저장된 호스트 삭제 전 확인하고 연결 해제·설정 작업을 UI 밖으로 옮기며 앱 종료 시 세션·포워드를 정리합니다.
- Claude 상태줄 헬퍼는 세션 ID를 검증하고 `GPUTERM_PAYLOAD` 환경 변수 전달을 없애며 더 안전한 임시 파일을 사용합니다. 헬퍼 변경을 적용하려면 각 모니터링 호스트에서 연동 설정을 다시 실행하거나 재설치하세요. 데스크톱 업데이트만으로 원격 파일이 바뀌지는 않습니다.

### 🔐 기본 보안
- **SSH 키 관리자** — **SSH keys**에서 Ed25519, RSA 3072/4096, ECDSA P-256/P-384/P-521 키를 생성합니다. 공개키 복사·저장, 로컬 이름 변경·삭제, passphrase를 지정한 개인키 내보내기와 명시적인 **Save without a passphrase**를 지원합니다. 개인키는 금고에, `keys.json`에는 공개 메타데이터와 프로필 연결만 저장합니다.
- 프로필의 **Sign in with key**에서 선택한 뒤 **Install on server**로 등록·로그인 검증 후 연결합니다. 일반 로그인 순서는 프로필 전용 관리 키 → 선택한 관리자 키 → 기존 키 파일·비밀번호·에이전트 흐름입니다. 로컬 키 삭제는 서버 공개키 해지가 아닙니다.
- **GpuTerm 관리 SSH 키** — 저장한 프로필의 **SSH key → Set up key**에서 Ed25519 키를 생성하고 `authorized_keys`에 등록합니다(700/600 권한, Windows 관리자는 `administrators_authorized_keys`). 새 키만으로 접속되는지 검증한 뒤 저장하며, 개인키는 암호화된 보안 저장소에서 메모리로 libssh2에 전달됩니다. **Export…**는 8자 이상 passphrase로 암호화한 OpenSSH 파일을 만들고, **Replace**/**Remove**는 서버 접근·권한이 허용하는 경우 이전 키 해지를 요청합니다
- 비밀번호, 키 패스프레이즈, 관리 개인키는 로컬 `credentials.enc` 보안 저장소에만 저장: GpuTerm 마스터 비밀번호를 Argon2id로 256비트 키로 유도하고, 전체 자격증명 페이로드를 AES-256-GCM으로 암호화·인증
- 기본적으로 마스터 비밀번호와 유도 키는 현재 실행 중에만 메모리에 유지합니다. 선택 기능인 **Touch ID / Windows Hello**를 켜면 유도 키 사본을 macOS 로그인 Keychain 또는 Windows DPAPI 보호 파일에 저장합니다. 마스터 비밀번호는 저장하지 않으며 `sessions.json`에 개인키·비밀번호를 넣지 않습니다
- **생체인식은 선택 기능입니다.** 금고를 연 뒤 사이드바 토글로 켜면 시작 시 한 번 시도하고 취소·실패 후에도 마스터 비밀번호로 열 수 있습니다. Linux는 비밀번호만 사용합니다. 저장 키를 읽거나 복호화하기 전 GpuTerm이 사용자 인증을 확인하며, 이 ad-hoc 빌드는 키를 생체인식 하드웨어에 암호학적으로 결합하거나 같은 OS 계정의 다른 허가된 프로세스 접근까지 막는 방식은 아닙니다
- 저장 세션의 비밀번호 입력란에는 보안 마스크만 표시하고 실제 비밀값은 웹뷰로 전달하지 않음; 빈 상태로 연결하면 보안 저장소 값을 재사용
- 최초 접속 시 SHA-256 호스트 키 지문을 확인하는 TOFU 프롬프트; 키가 바뀌면 이전·새 지문을 함께 표시하고 명시적으로 승인한 경우에만 교체
- ProxyJump 또는 LLM 터널이 참조하는 프로필은 삭제할 수 없으며, 정상 삭제 시 터미널·포워딩·모니터링 연결과 메모리 자격증명을 먼저 정리한 뒤 UI에서 제거
- 프로덕션·개발 창 모두에 제한적인 Tauri Content Security Policy 적용

> **자격 증명 저장:** 1.1.2-beta부터 비밀번호는 이전 OS 자격 증명 항목 대신 Argon2id/AES-256-GCM 금고를 사용하며 이전 항목은 가져오지 않습니다. 1.3.6-beta의 생체인식은 명시적 선택 예외로, 개별 SSH·DB 비밀번호 대신 금고 잠금 해제용 유도 키를 Keychain/DPAPI로 보관합니다. 마스터 비밀번호만 사용하려면 이 기능을 끈 상태로 두세요.

## 모니터링 지원 범위

| 지표 | Linux | macOS (Apple Silicon) | Windows (OpenSSH Server) |
| --- | :-: | :-: | :-: |
| CPU 모델 · 코어 · 사용률 | ✅ | ✅ (P/E 코어 구성) | ✅ |
| Load average | ✅ | ✅ | — (Windows에 개념 없음) |
| 메모리 + 스왑 | ✅ | ✅ (활성 상태 보기 기준) | ✅ (페이지 파일을 스왑으로) |
| 디스크 / 마운트 | ✅ | ✅ | ✅ (고정 드라이브) |
| 로그인 사용자 | ✅ `who` | ✅ `who` | ✅ `quser` (Home 에디션 제외) |
| 컨테이너 / Kubernetes | ✅ 원격 호스트 | — | — |
| PostgreSQL / MySQL / MariaDB | ✅ 원격 CLI | ✅ 원격 CLI | — |
| NVIDIA GPU (사용률·VRAM·전력·온도·프로세스) | ✅ `nvidia-smi` | — | ✅ `nvidia-smi` |
| AMD GPU | ✅ `rocm-smi` 또는 `amd-smi` (제공되는 사용률·VRAM·전력·온도·프로세스) | — | ◐ WDDM 카운터 (사용률 + VRAM) |
| Intel GPU | ◐ `xpu-smi` / `intel_gpu_top` | — | ◐ WDDM 카운터 (사용률 + VRAM) |
| Apple GPU | — | ◐ 사용률 + 메모리 (전력·온도는 root 필요) | — |
| CPU 온도 | ✅ hwmon(`coretemp`/`k10temp`/`zenpower`) 또는 `/sys/class/thermal` | — (root `powermetrics` 필요) | ◐ ACPI thermal zone, 펌웨어 의존, **다이 온도 아님** |
| DIMM 온도 | ◐ `jc42`(DDR3/DDR4 ECC) 또는 `spd5118`(DDR5, 커널 6.10+)가 있을 때만 | — | — (WMI/CIM 인터페이스 없음) |
| NVMe / 드라이브 온도 | ✅ `nvme` / `drivetemp` hwmon | — | ✅ `GetReliabilityCounter`의 SMART 값 |
| AGY · Codex · Claude Code 프로세스 트리 | ✅ `ps` | ✅ `ps` | ✅ CIM + `Get-Process` |
| Ollama / vLLM / SGLang / TGI / llama.cpp / OpenAI 호환 / Triton | ✅ HTTP | ✅ HTTP | ✅ HTTP |
| 상세 팝오버 (코어별 CPU, 상위 프로세스) | ✅ | ✅ (코어별은 root 필요) | ✅ |

✅ 전체 지원 ◐ 부분 지원 ([알려진 제한](#로드맵--알려진-제한) 참고) — 실행되는 원격 명령 목록은 [사용법](#사용법)에 있습니다.

## 설치

### 빌드된 설치 파일

[최신 릴리스](https://github.com/fortranmentis/GPUTERM/releases)에서 내려받으세요:

| OS | 파일 | 비고 |
| --- | --- | --- |
| Windows 10/11 (x64) | `GpuTerm_x.y.z_x64-setup.exe` | NSIS 설치 프로그램 |
| macOS (Apple Silicon) | `GpuTerm_x.y.z_aarch64.dmg` | Intel Mac은 현재 소스 빌드 필요 |
| Debian / Ubuntu (x64) | `GpuTerm_x.y.z_amd64.deb` | `sudo apt install ./GpuTerm_*.deb` |
| Linux (x64, 포터블) | `GpuTerm_x.y.z_amd64.AppImage` | `chmod +x` 후 실행. 앱 안에서 업데이트됨 |

<details>
<summary>"알 수 없는 게시자" / Gatekeeper 경고 안내</summary>

베타 빌드는 신뢰된 게시자/개발자 인증서 서명과 공증이 없어 첫 실행 시 OS가 경고할 수 있습니다. macOS 앱 번들은 내부 Mach-O 코드부터 최종 앱 번들 순서로 완전한 ad-hoc 서명을 적용하고, DMG 게시 전에 무결성을 검증합니다:

- **Windows** — SmartScreen이 *"Windows의 PC 보호"*를 표시: **추가 정보 → 실행**을 클릭하세요.
- **macOS** — Gatekeeper가 ad-hoc 서명 앱을 차단하면 **GpuTerm.app 우클릭 → 열기 → 열기**, 또는 한 번만 `xattr -cr /Applications/GpuTerm.app`을 실행하세요.

설치 파일은 태그된 소스로부터 GitHub Actions에서 빌드되므로([릴리스 & CI](#릴리스--ci) 참고) 무엇이 들어갔는지 언제든 검증할 수 있고, 아래 안내로 직접 빌드할 수도 있습니다.

앱을 `/Applications`에 복사한 뒤 다음 명령으로 봉인된 번들을 직접 검증할 수 있습니다:

```bash
codesign --verify --deep --strict --verbose=2 /Applications/GpuTerm.app
```

</details>

### 업데이트

1.3.8-beta부터 GpuTerm은 실행 직후와 6시간마다 GitHub에 새 릴리스가 있는지 확인합니다. 새 버전이 있으면 릴리스 노트와 함께 **Update**, **Later**, **Skip this version** 버튼이 있는 창을 띄웁니다. **Update**를 누르면 새 빌드를 내려받아 앱에 들어 있는 공개키로 서명을 확인한 뒤 설치하고, **Restart now**로 다시 시작할 수 있습니다. 사이드바 맨 아래의 **Check for updates**는 같은 확인을 직접 실행하며, 설치된 버전도 보여 줍니다.

- 업데이터가 들어간 첫 빌드는 한 번 직접 설치해야 합니다. 그다음 릴리스부터는 앱 안에서 설치할 수 있습니다.
- **Debian/Ubuntu `.deb` 설치**는 패키지 관리자가 관리하므로, 설치 대신 릴리스 페이지를 엽니다. AppImage는 스스로 업데이트됩니다.
- 업데이트는 위의 OS 코드 서명과 별도로 GpuTerm 전용 업데이트 키로 서명됩니다. 서명이 맞지 않는 업데이트는 설치하지 않습니다.

### 소스에서 빌드

**필수 구성 요소:** [Node.js](https://nodejs.org) ≥ 20, npm ≥ 10, [Rust](https://rustup.rs) stable, OS별 [Tauri 필수 구성 요소](https://tauri.app/start/prerequisites/).

<details>
<summary>OS별 필수 구성 요소 상세</summary>

**Windows**
- Visual Studio Build Tools 2022 (*Desktop development with C++* 워크로드)
- WebView2 Runtime (Windows 10/11에는 기본 포함)
- Git for Windows
- [Strawberry Perl](https://strawberryperl.com) (`winget install StrawberryPerl.StrawberryPerl`) — SSH 라이브러리가 사용하는 내장 OpenSSL 컴파일에 필요

**macOS**
```bash
xcode-select --install
```

**Linux (Debian/Ubuntu)**
```bash
sudo apt update
sudo apt install -y libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

</details>

```bash
git clone https://github.com/fortranmentis/GPUTERM.git
cd GPUTERM
npm install

# 개발 모드로 데스크톱 앱 실행
npm run tauri:dev

# 배포용 패키지 빌드 (출력: src-tauri/target/release/bundle)
npm run tauri:build
```

> `npm run dev`는 Vite 프론트엔드만 실행합니다 — 레이아웃 작업에는 유용하지만 SSH/SFTP/텔레메트리는 Tauri 앱 전체가 필요합니다.

## 사용법

1. **로컬 보안 저장소 잠금 해제** — 최초 실행 시 GpuTerm 마스터 비밀번호를 만들고, 이후 실행부터는 앱을 켤 때 한 번 입력해 저장된 자격증명을 잠금 해제합니다.
2. **프로필 생성** — 사이드바에 host, port, username과 비밀번호 또는 개인키 경로를 입력합니다. **New**로 새 프로필을 시작하고 **Save**로 저장합니다(입력한 비밀번호는 보안 저장소에 저장). 선택한 프로필 옆 연필 버튼으로 수정할 수 있습니다. 경유 접속이 필요하면 저장된 프로필을 **Jump host**로 지정하세요.
3. **접속** — 최초 접속 시 서버의 SHA-256 호스트 키 지문을 보여주고 신뢰 여부를 확인받습니다. 여러 서버에 동시에 접속할 수 있으며, 연결된 프로필에는 초록 점이 표시되고 클릭하면 해당 세션으로 화면이 전환됩니다.
4. **터미널 분할** — 열 나누기 버튼으로 포커스된 세션의 새 셸을 열거나, **+** 버튼으로 다른 저장 세션을 추가합니다. 추가 전에 왼쪽·오른쪽·위·아래 배치와 새 창의 초기 크기를 선택할 수 있습니다.
5. **작업** — 터미널에 입력하고, 원격 SFTP 패널로 파일을 끌어다 놓거나 붙여넣고, 하단 바에서 실시간 지표를 확인하세요. CPU / RAM / Disk / GPU / Users를 클릭하면 상세 팝오버가 열리며, 드래그·크기 조절은 물론 ↗ 버튼으로 별도 창 분리도 가능합니다.
6. **LLM 런타임 등록 (선택)** — 모니터링 바의 **LLM RUNTIME** 카드를 클릭한 뒤 **Add**를 누르세요. 세션에 종속되지 않으므로 아무것도 연결하지 않은 상태에서도 동작합니다.

<details>
<summary>GpuTerm 관리 SSH 키 설정</summary>

- 보안 저장소를 잠금 해제하고 원격 프로필을 저장·선택한 뒤, 유효한 비밀번호·키 파일·에이전트 자격 증명을 준비하세요. **SSH key → Set up key**는 서버 공개키 파일을 명시적으로 변경합니다. ProxyJump는 경유 호스트별 자격 증명을 사용합니다.
- 설정에 성공하면 일반 연결은 관리 키를 먼저 사용합니다. 패널에서 공개키와 SHA-256 지문을 확인하세요. 새 키 검증은 최종 호스트에서 새 키만 사용하므로 비밀번호나 에이전트 성공으로 키 거부가 가려지지 않습니다.
- 백업은 **Export…**에서 8자 이상 passphrase를 두 번 입력하고 저장합니다. 암호화된 OpenSSH 개인키와 옆의 `.pub` 파일이 생성됩니다. 내보낸 파일과 passphrase를 안전하게 보관하세요.
- **Replace**는 새 키 검증 후 이전 키 삭제를 시도합니다. **Remove**는 기본적으로 서버 키도 삭제하며, 서버 옵션을 끄면 로컬에서만 잊습니다. 프로필 삭제·보안 저장소 초기화도 서버 공개키를 남깁니다. 정리 실패가 보고되면 서버에서 직접 해지를 확인하세요.

</details>

<details>
<summary>터미널 분할 조작</summary>

- **열 나누기** 버튼은 현재 포커스된 세션에 독립적인 PTY 셸을 하나 더 엽니다.
- **+** 버튼은 저장 프로필 목록을 표시합니다. 이미 연결된 세션은 즉시 추가되고, 미연결 프로필은 접속 전에 비밀번호/키 패스프레이즈(필요한 경우 점프 호스트 비밀번호)를 입력받습니다.
- **터미널** 버튼은 포커스된 서버에서 실행 중인 tmux 세션 목록을 표시합니다. 세션을 클릭하면 새 창에서 attach 하므로, `Ctrl-B d` 로 detach 해도 창이 닫히지 않고 셸 프롬프트로 돌아옵니다. 아래 입력란으로 새 세션을 만들 수 있고(이름을 비우면 tmux가 번호를 붙입니다), 각 행의 **×** 는 해당 세션을 종료합니다.
- **스니펫** 버튼은 재사용 명령을 전체 또는 포커스된 프로필 전용으로 저장합니다. **모양** 버튼은 테마·폰트·글자 크기를 선택하고 현재 플랫폼용 터미널 단축키 표를 보여 줍니다.
- 최대 4개 셀을 가로·세로로 중첩할 수 있습니다. 초기 크기를 20~80%로 선택한 뒤 구분선을 드래그해 비율을 조절할 수 있으며, 서로 다른 세션을 섞으면 각 셀에 프로필 이름이 표시됩니다.
- 셀을 클릭하면 분할 배치를 유지한 채 해당 세션이 SFTP·텔레메트리 대상이 됩니다. 셀의 **×** 버튼은 해당 터미널 창을 닫습니다.
- 예기치 않은 전송 연결 종료는 네트워크·슬립 복귀 후 자동 재시도합니다. 사용자가 직접 끊었거나 인증 실패·호스트 키 변경이 발생한 경우에는 뒤에서 임의로 재접속하지 않습니다.

tmux 선택기는 선택 기능이며 서버에 아무것도 설치하지 않습니다. 로컬 또는 원격 Unix 호스트에 `tmux`가 이미 있어야 하며, GpuTerm은 로그인 `PATH`와 Homebrew, `/usr/local`, 사용자 로컬, Snap의 일반적인 경로를 확인합니다. 네이티브 Windows 호스트는 미지원으로 표시되며, WSL은 Linux SSH 서버로 연결해 사용할 수 있습니다.

</details>

<details>
<summary>SSH config 가져오기와 포트 포워딩</summary>

- **New** 옆의 **Import** 아이콘으로 `~/.ssh/config`를 미리 봅니다. 그 옆의 열쇠 아이콘은 **SSH keys**를 엽니다. 두 버튼은 접근성 이름과 마우스 도움말을 유지하면서 아이콘만 표시해 사이드바 상단의 **New** 버튼 공간을 확보합니다. GpuTerm은 `Include`(`~/.ssh` 기준 상대 경로, `conf.d/*` 같은 glob 포함)를 따라 읽고, `~/`·`%d` 개인키 경로와 `ProxyJump`를 해석하고 프로필 이름 충돌을 표시한 뒤 선택한 항목만 가져옵니다.
- 저장 프로필의 **Port forwards**를 펼쳐 로컬(`-L`), 원격(`-R`), SOCKS5 동적(`-D`) 규칙을 추가합니다. 저장 규칙은 프로필 접속 시 시작되고 **Start once**는 현재 연결에서만 실행됩니다.
- 바인드 주소와 포트는 저장 전에 검증하며, 실시간 목록에서 시작·실행·오류 상태와 전송 바이트를 확인할 수 있습니다. 포워드를 중지해도 SSH 터미널 연결은 유지됩니다.
- 1024 미만 포트도 입력할 수 있지만 실제 바인딩에는 운영체제 권한이 필요할 수 있습니다.

</details>

<details>
<summary>작업 공간 패널 조작</summary>

- 호스트 선택창, SFTP 브라우저, 모니터링 바는 각각 헤더에 방향성 닫기 버튼이 있습니다.
- 숨긴 창은 대응하는 작업 공간 가장자리에서 다시 엽니다: 호스트 선택창은 왼쪽 상단, SFTP는 오른쪽 상단, 모니터링은 오른쪽 하단입니다.
- 각 창의 열림/닫힘 상태는 로컬에 저장됩니다. SFTP를 닫으면 터미널 너비가, 모니터링을 닫으면 터미널 높이가 확장됩니다.

</details>

<details>
<summary>SFTP 전송 상세</summary>

- 여러 파일이나 폴더를 한 번에 드롭할 수 있으며, 최상위 항목마다 진행률·상태·오류를 개별 보고하는 큐 항목이 됩니다. 폴더 내용은 재귀적으로 전송됩니다.
- 진행 중인 전송은 큐에서 개별적으로 취소할 수 있습니다.
- 대상이 이미 있으면 파일 교체 또는 기존 폴더 병합 전에 확인을 요청합니다.
- 원격 항목은 인라인으로 이름을 바꾸거나 원격 폴더 위로 끌어 다운로드 없이 이동할 수 있으며, 대상 이름이 이미 있으면 이동을 거부합니다.
- 업로드는 숨은 `.gputerm-part` 경로에서 원격 rename으로 확정합니다. SFTP v3 덮어쓰기 우회 후에도 최종 rename이 실패하면 유일한 완전 복사본을 지우지 않고 복구용 part 경로를 안내합니다.
- Explorer, Finder, Nautilus 밖에서 끌어온 파일과 폴더는 네이티브 데스크톱 경로를 사용하며, Nautilus 등 호환 파일 관리자에서 복사한 항목은 포커스된 원격 패널에 붙여넣을 수도 있습니다.
- 로컬 폴더는 한 번 클릭해 전송 대상으로 선택하고 더블클릭해 엽니다. 원격/로컬 목록 사이 구분선은 드래그하거나 방향키로 조절할 수 있습니다.
- 원격 열 헤더를 클릭해 정렬할 수 있습니다. 이름/종류는 오름차순, 용량/수정일은 내림차순으로 시작하며 다시 클릭하면 방향이 바뀌고, 디렉터리 이동·새로고침 중에도 선택이 유지됩니다.
- 심볼릭 링크는 순환과 선택한 트리 밖으로의 예기치 않은 이동을 막기 위해 재귀 전송에서 제외됩니다.
- 마지막 로컬 디렉토리는 다음 실행 시 복원됩니다.

</details>

<details>
<summary>텔레메트리 설정</summary>

- **Interval:** 1, 2(기본), 5, 10초 — 상세 팝오버도 같은 주기로 폴링합니다.
- **Mode:** GPU + System, GPU only, System only.
- **Ignore FS:** 디스크 요약에서 숨길 파일시스템 타입을 쉼표로 구분해 지정 (기본: `tmpfs`, `devtmpfs`, `squashfs`, `proc`, `sysfs`, `cgroup`, `cgroup2`, `overlay`, `devfs`, `autofs`). 디스크 팝오버에서 일시적으로 표시할 수 있습니다.
- 수집 주기, 표시 모드, 숨길 파일시스템 설정은 `app_settings.json`에 저장되어 다음 실행 때 그대로 복원됩니다.
- 마운트 우선순위는 `/` → `/home` → `/data` → `/mnt*` → `/media*` → 드라이브 문자 → 기타이며, 사용률 80% 이상은 경고, 90% 이상은 위험으로 표시됩니다. 요약 카드의 긴 경로는 말줄임되고 전체 값은 hover와 디스크 상세창에서 확인할 수 있습니다.
- **AI DASH:** System이 포함된 모드에서 AGY·Codex·Claude Code용 360px 요약 카드를 표시합니다. 얇은 2열 게이지로 사용 가능한 5시간·주간 잔여량을 모두 동시에 보여주며, 미지원 기간은 `n/a`, 만료된 값은 `reset`, 잔여량 25%·10% 이하는 각각 경고·위험 색상으로 표시합니다. 중복 세션은 가장 최신 계정 스냅샷 하나를 공유합니다. 상세창에서는 컨텍스트·토큰을 기본으로 접고 CPU·메모리는 전체 자식 트리를 합산합니다. Codex는 계정 단위 `account/rateLimits/read` 값과 명시적인 세션 로그 대체값을 사용하고, Claude Code 값은 [Claude Code 사용 한도](#claude-code-사용-한도)의 status line에서 옵니다. AGY는 5분마다 숨은 PTY에서 `/usage`를 실험적으로 판독해 Gemini와 Claude/GPT 그룹을 분리하며, 성공·실패 표본의 최근 24시간 추이를 표시하고 값을 읽을 수 없을 때는 추정하지 않습니다.

</details>

<details>
<summary>실제 LLM 런타임 연결 방법</summary>

모든 지원 런타임은 같은 방식으로 설정합니다. **LLM RUNTIME → Add**에서 종류를 고르고 주소를 입력한 뒤 **Test connection**으로 확인하고 **Add**를 누르세요. `http`와 `https`만 허용하며 끝의 `/`·경로·쿼리는 제거되므로 `http://host:11434/`와 `http://host:11434`는 같은 인스턴스입니다. 같은 런타임을 같은 주소로 두 번 등록할 수 없습니다.

**Ollama** — 기본 주소는 `http://<host>:11434`입니다. Ollama는 기본적으로 `127.0.0.1`에만 바인딩하므로, 다른 PC에서 모니터링하려면 `OLLAMA_HOST=0.0.0.0:11434`로 실행(또는 서비스 유닛에 설정)하고 방화벽을 열거나, 아래의 SSH 터널을 쓰면 loopback 그대로 둘 수 있습니다. API 키는 필요 없습니다. GpuTerm은 매 폴링마다 `/api/ps`를, 5분마다 `/api/tags`를 읽습니다.

**vLLM** — 기본 주소는 `http://<host>:8000`, 즉 `vllm serve`에 준 `--host`/`--port`입니다. `--api-key`로 실행했다면 같은 값을 **API key** 칸에 입력하세요. 모든 요청에 `Authorization: Bearer …`로 전송하며 값은 암호화된 보안 저장소에 보관합니다. `/metrics`는 기본 활성화되어 있으며, `--disable-log-stats`로 실행한 서버는 서빙 지표를 노출하지 않으므로 `0`이 아니라 사용 불가로 표시합니다. GpuTerm은 매 폴링마다 `/health`와 `/metrics`를, 1분마다 `/v1/models`를 읽습니다.

**SGLang, TGI, llama.cpp, OpenAI 호환 서버, Triton** — 런타임과 맞는 어댑터를 선택하면 각 서버의 읽기 전용 네이티브 엔드포인트를 사용합니다. SGLang·llama.cpp는 `/health`, `/v1/models`, `/metrics`, TGI는 `/health`, `/info`, `/metrics`, 일반 OpenAI 호환 서버는 `/v1/models`, Triton은 `/v2/health/ready`, `/v2/models/stats`를 읽습니다. llama.cpp의 Prometheus 지표는 `llama-server --metrics`가 필요하며, 꺼져 있으면 `0` 대신 비활성 상태를 설명합니다.

`https` 주소는 운영체제 신뢰 저장소로 인증서를 검증하므로, 사내 CA가 이미 해당 PC에 신뢰 등록되어 있으면 별도 설정 없이 동작합니다.

**또는 런타임을 loopback에 그대로 두고 SSH로 터널링하세요.** **Reach through**를 `Direct` 대신 저장된 SSH 프로필로 바꾸면 주소가 *그 호스트에서* 해석됩니다. 즉 `http://127.0.0.1:11434`가 원격 머신 자신의 loopback에 붙은 런타임에 닿습니다 — `0.0.0.0` 바인딩도, 방화벽 규칙도, `netsh portproxy`도 필요 없고 트래픽은 SSH 안으로 지나갑니다. GpuTerm은 프로필당 SSH 연결 하나(그 호스트의 모든 터널 인스턴스가 공유)를 열고 인스턴스당 loopback 포트 하나를 포워딩합니다.

고르기 전에 알아 둘 두 가지:

- **SSH 호스트 키가 먼저 신뢰되어 있어야 합니다.** **Test connection**을 한 번 누르세요 — 지문 프롬프트가 뜰 수 있는 유일한 곳입니다. 백그라운드 폴러는 물어볼 방법이 없기 때문입니다. 신뢰한 뒤에는 한 폴링 주기 안에 모니터링이 스스로 시작됩니다.
- **포워딩된 loopback 포트는 앱이 켜져 있는 동안 계속 열려 있고, 같은 PC의 아무 프로세스나 그 포트로 원격 런타임에 닿을 수 있습니다.** 손으로 돌리는 `ssh -L`과 정확히 같고 그보다 나쁘지는 않지만, LAN 주소를 직접 폴링하는 것과는 분명히 다른 점입니다.

`https`는 터널링할 수 없습니다. 요청이 `127.0.0.1`에 도착하므로 인증서가 그 주소로 검증되어 일치할 수 없습니다. GpuTerm은 나중에 실패하게 두지 않고 저장하는 시점에 거부합니다.

</details>

<details>
<summary>지원하지 않는 지표와 그 이유</summary>

| 표시하지 않는 값 | 이유 |
| --- | --- |
| Ollama 요청 수·대기열·TTFT·tokens/s | `/api/ps`와 `/api/tags`가 제공하지 않습니다. 요청 단위 값은 추론 응답에만 존재하는데 GpuTerm은 추론 요청을 보내지 않습니다 |
| Ollama 현재 컨텍스트 사용량 | 설정된 최대값만 공개됩니다. 그래서 *설정된 최대 컨텍스트*로 표기합니다 |
| vLLM `num_requests_swapped` | 최신 vLLM에서 제거되었습니다. `0`이 아니라 *지원하지 않음*으로 표시합니다 |
| histogram이 없을 때의 vLLM 백분위 | 일부 빌드는 `_bucket` 시리즈를 내보내지 않거나 `--disable-log-stats`로 실행됩니다. 가짜 값을 만들지 않고 비워 둡니다 |
| Ollama 비VRAM 상주량을 RAM으로 | `size - size_vram`은 CPU 오프로딩 추정치이지 시스템 RAM 실사용량이 아니므로 그렇게 표기합니다 |

</details>

<details>
<summary>텔레메트리가 실행하는 원격 명령</summary>

모든 지표는 표준 도구를 SSH로 실행해 수집합니다 — 서버에 아무것도 설치하지 않습니다.

| 섹션 | Linux | macOS | Windows |
| --- | --- | --- | --- |
| CPU | `/proc/stat`, `/proc/loadavg`, `/proc/cpuinfo`, `nproc`, `lscpu` | `sysctl`(모델·코어·P/E 구성·loadavg), `top -l 2` | `Win32_Processor`, `Win32_PerfRawData_PerfOS_Processor` (CIM) |
| 메모리 | `/proc/meminfo` | `sysctl hw.memsize`, `vm_stat`, `vm.swapusage` | `Win32_OperatingSystem`, `Win32_PageFileUsage` (CIM) |
| 디스크 | `df -P -T -B1` | `df -P -k` + `mount` | `Win32_LogicalDisk` (고정 드라이브) |
| 사용자 | `who` | `who` | `quser` |
| GPU | `nvidia-smi`(NVIDIA), `rocm-smi --json`, rocm-smi가 없거나 실패하면 `amd-smi --json`(AMD/ROCm), `xpu-smi` / `intel_gpu_top`(Intel), 미수집 어댑터는 `/sys/class/drm/card*/device` | `ioreg -c IOAccelerator` (Apple GPU 사용률, root 불필요) | `nvidia-smi`(NVIDIA, 전체 지표); AMD/Intel은 WDDM GPU 성능 카운터(사용률 + VRAM) |
| 온도 | `/sys/class/hwmon/hwmon*/{name,temp*_label,temp*_input,temp*_max,temp*_crit}`, `/sys/class/thermal/thermal_zone*/{type,temp}` | — (권한 없이 읽을 수 있는 경로 없음) | `root\WMI`의 `MSAcpi_ThermalZoneTemperature`(CPU zone), `MSFT_PhysicalDisk` + `GetReliabilityCounter`(드라이브) |
| 상위 프로세스 | `ps -eo … --sort=-%cpu` / `--sort=-rss` | `ps -Ao … -r` / `-m` | `Get-Process` (2회 샘플 CPU 델타) |
| AI DASH | `ps -axo …`; 공급자 메타데이터; Codex 계정 한도 조회; 선택적 AGY `/usage` PTY 판독 | 동일 | `Win32_Process` + `Get-Process`; 공급자 메타데이터, Codex 계정 한도 조회, 선택적 AGY `/usage` ConPTY 판독 |

LLM 런타임 모니터링만은 예외로 원격 명령을 전혀 실행하지 않습니다. 등록한 주소로 데스크톱에서 읽기 전용 HTTP GET만 보내며, 어댑터별 엔드포인트는 [실제 LLM 런타임 연결 방법](#사용법)에 정리되어 있습니다. 추론 요청이나 서버 상태 변경은 하지 않습니다.

온도의 메타데이터(드라이버 이름, 센서 라벨, 벤더 임계값)는 연결마다 한 번만 조사하고 이후에는 값만 다시 읽습니다. Windows 드라이브 온도는 최대 30초에 한 번 별도 명령으로 읽어 잠든 하드디스크를 폴링으로 깨우지 않으며, 묶음 PowerShell 스크립트에는 의도적으로 넣지 않았습니다 — 거기서 느린 드라이브 하나가 실패하면 CPU·메모리·디스크·사용자 오류가 한꺼번에 설정되는데, 그것이 바로 재연결 로직이 '전송이 죽었다'고 읽는 상태이기 때문입니다.

명령은 전용 SSH 연결에서 3초 타임아웃으로 실행됩니다(Windows는 PowerShell 기동 시간을 감안해 10초). Codex 계정 조회는 5초, 실험적 AGY PTY 판독은 15초 타임아웃을 사용합니다. Windows 명령은 폴링마다 하나의 PowerShell 5.1 스크립트로 묶으며 OpenSSH 기본 셸이 cmd.exe든 PowerShell이든 동작합니다. 짧은 스크립트는 `-EncodedCommand`로 보내고, 큰 스크립트는 내용 해시 이름으로 SFTP 업로드한 뒤 `-File`로 실행합니다 — UTF-16LE base64가 스크립트를 약 2.7배로 부풀리는데 exec 요청을 처리하는 cmd.exe의 한계가 8,191자이기 때문입니다. 업로드된 스크립트는 `~/.gputerm/scripts`에 두고 내용이 바뀔 때만 다시 전송하며 7일 후 정리합니다. 서버에 아무것도 설치하지 않고 관리자 권한도 필요 없습니다. Windows 로컬 세션에서는 동일한 수집기를 시스템 PowerShell로 직접 실행하되 `CREATE_NO_WINDOW`와 명시적인 UTF-8 텍스트 출력을 적용해 폴링 콘솔 창이 뜨지 않고 지역화된 JSON 필드도 보존됩니다. GpuTerm이 원격 OS와 GPU 도구를 호스트별로 감지해 각 카드에 벤더 태그를 표시합니다. `intel_gpu_top`은 root 또는 `CAP_PERFMON`이 필요하고, Apple GPU의 전력·온도는 root `powermetrics`가 필요해 n/a로 표시됩니다. Linux DRM/sysfs는 더 풍부한 벤더 수집기에 잡히지 않은 GPU의 어댑터 정보와 드라이버가 제공하는 사용률/VRAM 카운터를 보완합니다. GPU 소스가 하나도 없으면 GPU 섹션만 '사용 불가'로 표시되고 나머지는 계속 동작합니다.

사용자가 Claude의 **연동 설정** 버튼을 누르는 경우를 제외하면 AI DASH 모니터링은 읽기 전용입니다. 프로세스 합계는 텔레메트리 주기마다, 세션 메타데이터는 최대 5초마다 갱신합니다. 계정 쿼터는 세션 컨텍스트와 분리되어 같은 공급자의 모든 세션에 동일한 최신값이 표시됩니다. Codex는 최대 60초마다 공식 계정 값을 조회하고 실패하면 가장 최신 시각의 세션 로그를 대체값으로 사용합니다. AGY가 실행 중이면 숨은 PTY의 시작 출력을 확인한 뒤 최초 감지 시와 이후 최대 5분마다 `/usage`만 정확히 한 번 전송하며 일반 `usage` 명령은 보내지 않습니다. 막대 옆 정밀 퍼센트를 반올림된 `remaining` 문구보다 우선하고 모델 목록과 초기화 시간을 함께 정규화합니다. 5분 버킷당 표본 하나를 최근 24시간(최대 288개) 동안 메모리에만 보관하고, 같은 앱 실행 중의 재연결은 기록을 공유하며, 실패 표본은 그래프의 단절로 나타나고 앱 종료 시 모두 폐기됩니다. 원문 터미널 출력은 파싱 후 폐기하며 프롬프트·응답·도구 인수·자격증명·환경 데이터는 직렬화하지 않습니다.

</details>

### AI 도우미용 MCP 서버

GpuTerm은 [MCP](https://modelcontextprotocol.io) 서버로 동작할 수 있어서 Claude Code, Claude Desktop, Codex, Cursor 같은 MCP 클라이언트가 연결된 호스트를 조회할 수 있습니다. 사이드바 맨 아래 **MCP**를 누르고 **Allow MCP clients**를 켠 뒤, 같은 창에서 클라이언트별 설정을 복사하세요. 예를 들어 Claude Code는 다음과 같습니다:

```bash
claude mcp add --scope user gputerm -- "/Applications/GpuTerm.app/Contents/MacOS/gputerm" --mcp-stdio
```

| 도구 | 기능 |
| --- | --- |
| `list_hosts`, `get_host_status`, `get_usage_history`, `find_free_gpus` | 호스트 목록, 최신 CPU/메모리/디스크/GPU 값, 최근 15분·60분 기록, 여러 호스트에서 비어 있는 GPU 찾기 |
| `list_gpu_processes`, `list_top_processes`, `list_containers`, `list_tmux_sessions`, `list_directory` | 텔레메트리 상세 창과 SFTP 브라우저와 같은 정보 |
| `get_llm_runtimes`, `get_active_alerts` | LLM 런타임 상태와 현재 켜져 있는 알림 |
| `run_command`, `read_file`, `kill_process` | **Allow actions**를 켰을 때만 제공. 호출할 때마다 GpuTerm에 확인 창이 뜸(기본은 거부, 2분 안에 답이 없으면 거부) |

- 클라이언트는 `gputerm --mcp-stdio`를 실행하고, 이 프로세스가 `127.0.0.1`로 실행 중인 앱에 중계합니다. 토큰은 서버가 켜질 때마다 새로 만들어지며 현재 사용자만 읽을 수 있는 파일에 저장됩니다. 네트워크에서 접속을 받지 않고, GpuTerm이 꺼져 있으면 도구가 그렇다고 알려 줍니다.
- 도구는 GpuTerm에서 **연결된** 호스트만 볼 수 있고, 같은 창에서 특정 호스트를 MCP에서 숨길 수 있습니다. 저장된 비밀번호와 키는 절대 노출되지 않습니다.
- 원격 파일에 AI 도우미를 조종하려는 문장이 들어 있을 수 있으므로, 명령 출력과 파일 내용, 파일 이름은 신뢰할 수 없는 데이터로 표시해 돌려줍니다.
- 모든 호출은 GpuTerm 데이터 폴더의 `mcp-audit.log`에 기록됩니다(1 MiB마다 교체).

### Claude Code 사용 한도

Claude Code는 5시간·7일 사용 한도를 세션 트랜스크립트에 기록하지 않습니다. 이 값을 공개하는 곳은 status-line hook뿐입니다. GpuTerm은 그 데이터를 AI DASH용으로 다시 게시하면서 자체 상태줄도 출력하는 스크립트를 함께 제공합니다.

가장 쉬운 설정 방법은 **AI DASH → Claude Code → 연동 설정**입니다. GpuTerm은 해당 로컬/SSH 호스트의 `settings.json`을 백업하고 헬퍼를 설치하며, 다른 사용자 status line이 있으면 덮어쓰지 않습니다. 아래 명령은 POSIX 호스트에서 수동으로 설정할 때 사용할 수 있습니다.

```bash
cp scripts/gputerm-claude-statusline.sh ~/.claude/gputerm-claude-statusline.sh && chmod +x ~/.claude/gputerm-claude-statusline.sh
```

그 다음 `~/.claude/settings.json`에 등록합니다.

```json
{
  "statusLine": {
    "type": "command",
    "command": "~/.claude/gputerm-claude-statusline.sh",
    "padding": 0
  }
}
```

상태줄에는 `Opus · ctx 8% · 5h 76% · wk 59% · $0.12`가 출력됩니다. 해당 세션의 `~/.cache/gputerm/agent-status/claude/<session-id>.json`을 기록하고, payload에 실제로 한도가 담겨 있을 때만 계정 단위 5시간·주간 창을 `~/.cache/gputerm/agent-status/claude/account.json`에 갱신합니다. GpuTerm은 `account.json`을 항상 파일명으로 읽으므로, 쿼터 없는 스냅샷을 쏟아내는 짧은 세션들이 유일하게 쓸모 있는 값을 가리지 못합니다. 모니터링하려는 모든 호스트(원격 포함)에 설치하세요. macOS 자동 설정은 운영체제에 기본 포함된 `osascript` 기반 JavaScript for Automation 헬퍼를 설치하므로 Python이 필요하지 않습니다. Windows 자동 설정은 `gputerm-claude-statusline.ps1`을 설치하고 절대 경로를 `powershell.exe` 명령으로 등록하므로 Claude Code가 Git Bash와 PowerShell 중 어느 셸을 선택해도 동작합니다. 지원 Windows에 기본 포함된 Windows PowerShell 5.1을 사용하며 Windows 헬퍼에도 Python이 필요하지 않습니다.

원격 설정은 헬퍼를 셸 명령에 embed하지 않고 SFTP로 전송하며, 모든 쓰기는 임시 파일에 쓴 뒤 unlink-후-rename으로 교체합니다(libssh2는 SFTP 버전 3에 고정되어 있고 v3의 rename은 기존 파일을 덮어쓸 수 없습니다). embed 방식은 신뢰할 수 없었습니다 — macOS/BSD `base64`는 위치 입력 파일을 거부하고, Windows PowerShell 형태는 와이어에서 약 23,000자에 달해 cmd.exe의 8,191자 한계를 넘습니다(Windows OpenSSH는 관리자가 `DefaultShell`을 바꾸지 않으면 exec 요청에 cmd.exe를 씁니다). 헬퍼와 `settings.json` 모두 임시 파일에 쓴 뒤 이름을 바꿔 넣으므로, 설정이 실패해도 동작하던 헬퍼가 빈 파일로 남지 않습니다. Windows 편집기와 PowerShell 리다이렉션이 붙이는 UTF-8 BOM도 허용합니다.

기록되는 필드는 세션 id, 작업 디렉터리, 모델 이름과 id, `context_window`(`current_usage` 포함), `cost.total_cost_usd`, `cost.total_duration_ms`, `rate_limits.{five_hour,seven_day}.{used_percentage,resets_at}`, 캡처 시각, 가능한 경우 에이전트 pid뿐입니다. 프롬프트·응답·도구 입출력·트랜스크립트 경로·세션 이름·저장소 정보는 복사하지 않습니다. 7일이 지난 스냅샷은 다음 실행에서 정리됩니다.

두 가지 조건은 Claude Code 자체에서 옵니다. `rate_limits`는 구독 계정에만 제공되며, 세션의 첫 응답 이후에 나타납니다. 잔여량을 추측하는 대신 실제로 막혀 있는 단계를 카드에 표시합니다 — 헬퍼 없음, 헬퍼가 비어 있음, status line 미설정, 다른 status line이 점유, 또는 설치 완료 후 첫 메시지 대기.

## 아키텍처

```
┌───────────────────────────── Tauri window ─────────────────────────────┐
│  React 19 + TypeScript + Zustand + xterm.js                            │
│    invoke() ──────────────► Tauri commands (Rust)                      │
│    listen() ◄────────────── terminal-output · remote-telemetry ·       │
│                             llm-runtime-telemetry · sftp-progress ·    │
│                             terminal-closed                            │
├────────────────────────────────────────────────────────────────────────┤
│  Rust backend (ssh2 / libssh2)                                         │
│    • 터미널        – 터미널 셀마다 전용 연결을 사용하는 PTY 셸           │
│    • 텔레메트리    – 자체 연결, 백오프 기반 자동 재연결                 │
│    • SFTP 작업     – 세션별로 재사용하는 "작업용" 연결 풀               │
│    • 대용량 전송   – 항목별 전용 연결, 재귀 전송·취소 가능               │
│    • LLM 런타임    – 세션과 무관한 HTTP 폴러(ureq), 인스턴스별 스레드,   │
│                      읽기 전용. 선택적으로 SSH direct-tcpip 포워드 경유  │
└────────────────────────────────────────────────────────────────────────┘
```

무거운 작업은 격리되어 있습니다: 블로킹 SSH I/O는 `spawn_blocking` 스레드에서 실행되어 UI가 멈추지 않으며, 셸·텔레메트리·전송이 각각 독립적으로 실패합니다.

**데이터 저장 위치** (Windows: `%APPDATA%\GpuTerm`, macOS: `~/Library/Application Support/GpuTerm`, Linux: `~/.config/GpuTerm`):

| 위치 | 내용 |
| --- | --- |
| `sessions.json` | 세션 프로필 — host, port, username, 키 *경로*, ProxyJump, 선택적 포워딩 규칙 |
| `known_hosts.json` | 승인된 SHA-256 호스트 키 지문 |
| `app_settings.json` | 마지막 로컬 SFTP 디렉토리, 터미널 모양, 모니터링 수집 주기·표시 모드·숨길 파일시스템, 경고 규칙 등 UI 설정 |
| `credentials.enc` | 버전이 포함된 Argon2id 매개변수와 AES-256-GCM으로 암호화·인증된 자격증명 전체 페이로드 |
| `credential_index.json` | 저장된 보안 항목을 화면에 표시할 때만 사용하는 비밀값 없는 세션 ID 목록 |
| `snippets.json` | 저장 명령 이름·본문·Return 동작·선택적 프로필 id. 자격증명은 저장하지 않음 |
| `llm_instances.json` | 등록한 LLM 런타임 인스턴스 — 이름·어댑터·URL·수집 주기·선택적 SSH 터널 프로필 id. API 키는 저장하지 않음 |
| `keys.json` | 키 이름·알고리즘·공개키·지문·프로필 연결. 개인키는 별도 금고 항목 |
| `db_instances.json` | DB 이름·종류·주소·사용자·SSH 프로필. 비밀번호는 `db:<id>` 금고 항목 |
| `vault_key.touchid` / 로그인 Keychain | 선택 기능의 비밀값 없는 표시 파일과 Touch ID 인증 후 읽는 OS 보호 금고 유도 키 |
| `vault_key.dpapi` | Windows Hello 인증 후 읽는 Windows 계정 DPAPI 보호 금고 유도 키 |

일반적인 금고 저장에서는 개인키·비밀번호를 암호화합니다. 명시적인 **암호 없는 개인키 내보내기**는 사용자의 선택으로 평문을 쓰며, SQL 모니터링은 위에서 설명한 비공개 임시 비밀번호 파일을 원격 호스트에 만듭니다. 키 파일 내용을 프로필 JSON에 복사하지 않습니다. 생체인식을 켜면 유도 키도 OS 계정 보호 방식으로 보관됩니다.

## 개발

```bash
npm run test                                    # 프론트엔드 테스트 (Vitest)
npm run typecheck                               # TypeScript 타입 검사
npm run lint                                    # ESLint (React hooks 규칙)
cargo test --manifest-path src-tauri/Cargo.toml # 백엔드 테스트
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings  # 린트
npm run build                                   # TypeScript + Vite 프로덕션 빌드
```

`.github/workflows/ci.yml`이 push와 pull request마다 위 전부를 실행하며, `src-tauri/Cargo.toml`에 선언된 MSRV로 `cargo check`도 함께 수행합니다.

<details>
<summary>프로젝트 구조</summary>

```
src/                    React 프론트엔드
  components/           TerminalPane, SftpBrowser, RemoteTelemetryBar, 팝오버…
  stores/               Zustand 스토어 (세션, 전송)
  utils/                공용 포맷터, 터미널 버퍼, 디스크 우선순위,
                        WebKit 한글 IME 워크어라운드
src-tauri/src/ssh/      Rust 백엔드
  terminal.rs           PTY 셸 + UTF-8 안전 리더
  system_monitor.rs     텔레메트리 루프, OS 감지, Linux 파서
  agent_monitor.rs      에이전트 프로세스 트리 + 읽기 전용 세션 메타데이터
  macos_monitor.rs      macOS 수집기 (sysctl, vm_stat, ioreg)
  windows_monitor.rs    Windows 수집기 (PowerShell CIM, WDDM GPU 카운터)
  gpu_monitor.rs        GPU 도구 감지 + 벤더별 파서
  resource_details.rs   CPU/RAM/GPU 상세 지표 수집
  sftp.rs               전송, 취소, SFTP 명령
  session.rs            연결, 호스트 키, 프로필, 연결 풀
```

</details>

### 릴리스 & CI

`v*` 태그를 푸시하면 [Release Build 워크플로](.github/workflows/release.yml)가 [RELEASE_NOTES.md](./RELEASE_NOTES.md)로 태그에 맞는 릴리스를 만들고, GitHub 호스트 러너에서 Windows `.exe`(NSIS), Debian `.deb`, macOS `.dmg`를 빌드해 태그에 첨부합니다. macOS 작업은 모든 내부 코드 객체를 안쪽부터 서명하고 최종 앱을 deep 서명·검증한 뒤 DMG를 만들며, 생성된 DMG를 다시 마운트해 내부 앱 서명을 재검증합니다. 모든 설치 파일이 성공하면 `SHA256SUMS.txt`도 게시합니다. Actions 페이지에서 기존 태그를 지정해 수동 실행할 수도 있습니다.

릴리스마다 서명된 업데이트 번들(NSIS 설치 파일, AppImage, ad-hoc 서명된 앱으로 만든 macOS `.app.tar.gz`, 각각의 `.sig`)과 [`scripts/make-updater-manifest.mjs`](scripts/make-updater-manifest.mjs)가 만드는 `latest.json`도 함께 올라갑니다. **v1.4.3** 같은 안정 버전 태그는 GitHub 정식 릴리스이자 **Latest**로 게시하고, 프리릴리스 접미사가 있는 태그는 프리릴리스로 유지합니다. 기존 베타 설치본도 주소 변경 없이 최신 버전으로 갱신하도록 고정 [`updater`](https://github.com/fortranmentis/GPUTERM/releases/tag/updater) 채널에 manifest를 계속 복사합니다. 배포 기반시설용 채널만 프리릴리스로 남으며, 버전별 1.4.3 릴리스는 정식입니다. 서명에는 저장소 secret `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`가 필요하며 [`src-tauri/tauri.release.conf.json`](src-tauri/tauri.release.conf.json)은 릴리스 빌드에서만 updater 번들을 켜므로 로컬 빌드에는 키가 필요 없습니다.

## FAQ

<details>
<summary><b>서버에 뭔가 설치되나요?</b></summary>

거의 없고, 사용자가 요청하지 않으면 절대 없습니다. 모든 지표는 읽기 전용 표준 명령(`nvidia-smi`, `cat /proc/...`, `sysctl`, PowerShell `Get-CimInstance` 등)을 SSH로 1회씩 실행해 수집합니다. 예외는 아래 세 가지뿐입니다.

- **LLM 런타임 모니터링은 원격 명령을 아예 실행하지 않습니다.** 등록한 주소로 내 PC에서 HTTP GET만 보냅니다. SSH 터널을 쓰면 포워딩 채널을 열지만 호스트에서 무언가를 실행하지는 않습니다.
- **Windows AI DASH는 수집기 스크립트를 업로드할 수 있습니다.** PowerShell 명령이 `cmd.exe` 명령줄 한도를 넘으면 접속 사용자의 `~/.gputerm/scripts`에 내용 기반 이름의 `.ps1`을 쓰고 `-File`로 실행합니다. 그 파일에는 GpuTerm의 수집기 코드만 들어 있고(자격증명·수집 결과 없음), 7일간 사용되지 않으면 자동 삭제됩니다.
- **Claude Code 사용량 모니터링은 status line 스크립트를 설치하지만, Set up을 눌렀을 때만 그렇습니다.** 모니터링 대상 호스트의 `~/.claude`에 `gputerm-claude-statusline.*`을 써서 Claude가 자기 한도를 공개하게 합니다. 그 외에는 아무것도 복사하지 않으며, 다른 지표 수집은 이 파일에 의존하지 않습니다.

</details>

<details>
<summary><b>비밀번호는 어디에 저장되나요?</b></summary>

비밀번호와 키 패스프레이즈는 `credentials.enc`에 저장됩니다. Argon2id(64 MiB, 3회 반복)로 256비트 키를 유도하고, 쓰기마다 새 nonce를 사용해 AES-256-GCM으로 암호화·인증합니다. 마스터 비밀번호는 메모리에만 두며 생체인식을 켠 경우에만 유도 키를 OS 보호 방식으로 보관합니다. `sessions.json`에는 호스트·키 경로·관리 공개키 메타데이터만 넣고 비밀값은 넣지 않습니다. 프로필 삭제는 자체 로컬 금고 항목을 지우며 서버 공개키는 별도로 해지해야 합니다.

이전 Keychain/Credential Manager/Secret Service 항목은 가져오거나 접근하지 않습니다. 업그레이드 후 SSH 비밀번호를 다시 입력하세요. 마스터 비밀번호를 잊으면 보안 저장소를 초기화할 수 있으며, 프로필은 유지되지만 저장 비밀번호는 다시 입력해야 하고 GpuTerm 관리 키는 사라집니다(미리 내보내거나 다시 설정하세요). [데이터 저장 위치](#아키텍처) 표를 참고하세요.

</details>

<details>
<summary><b>원격 호스트에 root/관리자 권한이 필요한가요?</b></summary>

핵심 지표에는 필요 없습니다. 일부 부가 지표만 권한이 필요하며 없으면 n/a로 표시됩니다: macOS의 코어별 CPU와 GPU 전력·온도(`powermetrics`), Windows의 프로세스 소유자, Linux의 `intel_gpu_top`(root 또는 `CAP_PERFMON`).

</details>

<details>
<summary><b>어떤 원격 OS를 지원하나요?</b></summary>

Linux, macOS(Apple Silicon 포함), 그리고 OpenSSH Server가 설치된 Windows를 지원합니다 — [지원 범위 표](#모니터링-지원-범위)를 참고하세요. 원격 OS는 접속 시 자동 감지되며, WSL은 Linux로, Windows의 MSYS/Cygwin/Git-Bash 셸은 Windows로 올바르게 인식됩니다.

</details>

<details>
<summary><b>설치할 때 OS가 경고를 띄우는 이유는?</b></summary>

베타 설치 파일에는 신뢰된 게시자/Developer ID 서명과 Apple 공증이 없기 때문입니다. macOS 번들은 무결성을 위해 완전한 ad-hoc 서명이 적용되지만 게시자 신뢰를 증명하지는 않습니다. [설치 경고 안내](#설치)의 1회성 SmartScreen/Gatekeeper 절차를 따르거나, 직접 소스에서 빌드하세요.

</details>

<details>
<summary><b>회사에서 쓰거나 상업 제품에 활용해도 되나요?</b></summary>

GpuTerm은 [PolyForm Noncommercial 1.0.0](./LICENSE)에 따라 개인·비상업 용도로 무료입니다. 이 소스를 활용한 유료 제품 출시를 포함한 상업적 이용은 해당 라이선스에서 허용되지 않습니다 — 상업용 라이선스는 메인테이너에게 문의하세요.

</details>

## 문제 해결

| 증상 | 확인 사항 |
| --- | --- |
| SmartScreen / Gatekeeper가 앱을 차단 | 신뢰된 게시자 서명/공증이 없는 베타의 정상 동작 — [서명 경고 안내](#설치) 참고 |
| Windows에서 `tauri:dev` 실패 | VS Build Tools 2022(C++ 워크로드)와 WebView2 Runtime 설치 후 터미널 재시작 |
| `cargo`를 찾을 수 없음 | [rustup](https://rustup.rs)으로 설치 후 터미널 재시작 (`%USERPROFILE%\.cargo\bin`이 PATH에 있어야 함) |
| SSH 인증 실패 | host/port/user/자격증명 확인; 서버가 해당 인증 방식을 허용하는지 확인 |
| 여러 키를 누르면 `Terminal stream failed: transport read` 표시 | 갱신된 v1.1.3-beta를 다시 받으세요. 잘못된 SSH 채널 flush를 제거하고 비차단 입력·PTY 크기 조절·keepalive를 직렬화했습니다 |
| 마스터 비밀번호가 틀렸거나 기억나지 않음 | 비밀번호를 확인하거나 **Reset vault**를 선택하세요. 프로필은 유지되지만 저장된 SSH 비밀번호와 GpuTerm 관리 키는 모두 삭제됩니다. 비밀번호는 다시 입력하고 키는 다시 설정하세요 |
| 호스트 키 불일치 | 다른 경로로 서버 지문을 검증한 뒤 `known_hosts.json`에서 이전 항목 제거 |
| GPU가 '사용 불가'로 표시 | GPU 도구(`nvidia-smi`, `rocm-smi`, `amd-smi`, `xpu-smi`, `intel_gpu_top`) 설치 또는 Linux `/sys/class/drm` 읽기 권한 확인 — 다른 지표는 무관하게 정상 동작 |
| Windows 하이브리드 PC에서 외장 GPU만 표시 | 최신 빌드로 업데이트하세요. WDDM GPU Engine 카운터가 아직 없는 유휴 Intel/AMD 어댑터도 `Win32_VideoController` 탐색 결과에서 유지합니다 |
| AI DASH 카드가 비어 있음 | 텔레메트리 계정에서 볼 수 있는 사용자로 `agy`, `codex`, `claude`가 실행 중인지 확인하세요. CPU/RAM은 프로세스 트리에서 표시되며 AGY 토큰/컨텍스트 메타데이터에는 모니터링 호스트의 `python3` 또는 `python`도 필요합니다 |
| Windows에서 Claude 연동 설정 후에도 잔여량이 `n/a` | **연동 설정**을 다시 눌러 이전 `%USERPROFILE%` Python 명령을 교체하고 Claude Code를 재시작한 뒤 작업공간 신뢰를 허용하고 메시지를 한 번 보내세요. 구독 한도는 첫 응답 이후 제공됩니다 |
| Windows 로컬 세션에서 콘솔 창이 반복 표시되거나 모니터링 데이터가 없음 | v1.1.6-beta에서 수정 — 앱을 업데이트하세요. 로컬 PowerShell 수집기는 콘솔 없이 UTF-8 출력으로 실행됩니다 |
| Windows 원격에서 "The system cannot find the path specified" 표시 | v1.0.9-beta에서 수정 — 이전 빌드는 PATH에 `uname` 포트가 있는 Windows 호스트를 Linux로 오인했습니다; 앱을 업데이트하세요 |
| 터미널에서 한글이 자모로 분리됨 | macOS/WebKit 클라이언트용으로 수정 완료 — 최신 릴리스로 업데이트하세요 |
| LLM 인스턴스가 `127.0.0.1`에서 `connection refused` | 상세 카드의 **Reached through**를 확인하세요. `Direct`는 *이* PC의 loopback을 뜻합니다. 런타임이 다른 호스트에 있다면 **Edit**에서 **Reach through**를 그 호스트의 SSH 프로필로 바꾸세요 |
| LLM 인스턴스가 `SSH host key not trusted` | 해당 인스턴스에서 **Test connection**을 한 번 눌러 지문을 승인하거나, 같은 SSH 세션을 터미널로 접속하세요. 백그라운드 폴러는 프롬프트를 띄울 수 없으며, 승인 후에는 자동으로 모니터링이 재개됩니다 |
| 온도가 전부 `n/a` 또는 *이 호스트에서 사용 불가* | WSL2·컨테이너·대부분의 VM은 `/sys/class/hwmon`을 통과시키지 않고, macOS는 모든 온도 소스가 root를 요구하므로 정상 동작입니다. CPU/RAM/Disk 상세창을 열면 어떤 인터페이스가 없는지 이유가 표시됩니다. 다른 지표는 그대로 동작합니다 |
| 베어메탈 Linux인데 RAM 온도가 없음 | `modprobe jc42`(DDR3/DDR4 ECC) 또는 `spd5118`(DDR5, 커널 6.10+)이 필요하고 **플랫폼이 SPD 버스를 노출해야** 합니다. 비 ECC 소비자용 보드는 대부분 노출하지 않으므로 올릴 드라이버 자체가 없습니다 |
| Linux에서 드라이브 온도가 없음 | NVMe는 `nvme` 드라이버의 hwmon 센서에서, SATA/SAS는 `modprobe drivetemp`로 읽습니다. USB 브리지 및 RAID 볼륨은 SMART를 통과시키지 않는 경우가 많습니다 |
| Windows CPU 온도가 이상해 보임 | 다이 온도가 아니라 ACPI thermal zone이며 흔히 섀시·표면 센서입니다. GpuTerm은 그렇게 라벨링하고 색을 칠하지 않습니다. Windows에는 권한 없이 다이 온도를 읽는 방법이 없습니다 |
| vLLM 지표가 전부 *지원하지 않음* | 서버가 `--disable-log-stats`로 실행되어 `/metrics`를 노출하지 않을 가능성이 큽니다. 해당 플래그 없이 다시 실행하세요 |

## 로드맵 / 알려진 제한

- 생체인식과 Keychain/DPAPI 접근은 앱에서 순서를 통제하며 하드웨어에 결합된 방식이 아닙니다. 실제 창과 ad-hoc 업데이트 후 접근 권한은 설치 기기에서 검증이 필요하며 Keychain이 별도로 허용을 물을 수 있습니다. 기능을 끄면 저장된 잠금 해제 키를 삭제하고 마스터 비밀번호 방식으로 돌아갑니다.
- 컨테이너는 서버 도구·소켓 권한·kubeconfig/RBAC에 의존하며 로컬·macOS·Windows 수집기나 RPM·Arch·Gentoo 전용 설치 파일을 추가한 것은 아닙니다. 배포판 파서는 테스트 데이터로 검증하며 모든 배포판·버전의 실기 검증은 아닙니다.
- SQL은 읽기 전용 통계 화면입니다. 미제공·권한 제한 지표는 미지원으로 표시하며 PostgreSQL 활동·복제 통계에는 적절한 권한이 필요합니다. 실제 런타임·클러스터·DB 검증은 환경에 의존합니다. 비밀번호 표준 입력은 한 줄 형식이며 강제 종료 시 임시 파일 정리가 남을 수 있습니다.
- 관리 SSH 키 설정에는 잠금 해제된 보안 저장소, 서버 공개키 파일 쓰기 권한, 추가 인증 없이 새 키를 받아 주는 서버가 필요합니다. 새 키 검증은 에이전트나 비밀번호로 우회하지 않습니다. 키 등록·해지는 원격 설정 변경이며 네트워크·권한 오류로 롤백이나 이전 키 정리가 실패할 수 있으므로 교체·삭제 시 서버에서도 해지를 확인하세요. 프로필 삭제나 보안 저장소 초기화만으로 서버 공개키가 해지되지는 않습니다.
- `amd-smi` JSON은 여러 구조의 테스트 데이터로 검증했으며 실제 AMD 서버 검증은 남아 있습니다. 없는 값은 미지원으로 표시하고 팬 속도·클럭은 수집하지 않습니다.
- SSH 응답 확인은 15초 유휴 후 시작하고 응답을 8초 기다려 합계 약 23초가 걸립니다. 초기 확인에 응답하지 않는 서버는 keepalive/TCP 방식으로 전환하므로 모든 서버에서 같은 감지 시간을 보장하지 않습니다. 실제 SSH 서버의 OTP·끊김 감지 검증은 남아 있습니다.
- 프로세스 종료는 신호 직전에 시작 식별자를 재확인하고 현재 계정 권한으로 실행합니다. PID 재사용 위험을 줄이지만 확인과 신호 전송이 원자적이지는 않습니다. OS 알림은 설치 상태와 시스템 알림 설정에 영향을 받으며, 전달에 실패해도 앱 안 경고를 확인할 수 있습니다.
- 로그인할 때마다 일회용 코드를 묻는 서버는 사용자가 직접 연 연결에서만 쓸 수 있습니다. 백그라운드 모니터링, SFTP, 포트 포워딩, LLM 터널은 각자 연결을 열기 때문에 코드를 물을 수 없어, 재시도하지 않고 그 사실을 표시합니다
- 사용률 기록과 경고 상태는 세션별로 메모리에만 있어 세션이 다시 연결되거나 앱을 다시 켜면 초기화됩니다. 경고 기준은 모든 호스트에 같게 적용됩니다
- 중단된 전송 이어받기 미지원
- `known_hosts.json`은 OpenSSH known_hosts 형식이 아닌 SHA-256 지문 JSON 사용
- 텔레메트리는 로컬 및 원격 Linux·macOS(Apple Silicon 포함)·Windows를 지원; Apple GPU 전력·온도와 코어별 CPU 사용률은 root `powermetrics`가 필요해 미표시
- GPU 모니터링은 `nvidia-smi`·`rocm-smi`·`amd-smi`·`xpu-smi`·`intel_gpu_top`·Linux DRM/sysfs·macOS `ioreg`·Windows WDDM 성능 카운터 사용; 공유 메모리 방식 GPU는 DRM에서 사용률만 제공하고 전용 VRAM·전력·온도는 n/a일 수 있음
- CLI 프로세스가 모니터링 사용자에게 보이면 에이전트 CPU/RAM/프로세스 트리 합계는 항상 제공됩니다. AGY 1.0 토큰/컨텍스트 메타데이터에는 모니터링 호스트의 Python 3가 필요합니다. AGY 실시간 쿼터/작업 상태, Claude 비용·구독 한도 등 공급자별 필드는 CLI 버전별 로그/status 스키마 차이 때문에 가능한 범위에서 수집하며 없는 값은 n/a로 표시됩니다
- Windows 원격: Windows PowerShell 5.1 이상 필요(기본 탑재); load average는 존재하지 않아 n/a로 표시; AMD/Intel GPU는 사용률·전용 VRAM만 제공(전력·온도 불가, Windows 10 1709+ 및 WDDM 2.x 드라이버 필요); 프로세스 소유자와 GPU 프로세스 커맨드라인은 관리자 권한이 필요해 n/a 또는 프로세스 이름으로 대체; Home 에디션에는 `quser`가 없어 사용자 섹션이 비어 있음; 내장+외장 하이브리드 호스트는 두 GPU 모두 표시(카운터는 DirectX 레지스트리의 어댑터 LUID로 정확히 매핑하며, 유휴 어댑터는 활동 카운터가 없어도 탐색 결과로 유지하고 해당 키가 없으면 위치 기반 휴리스틱으로 폴백)
- 온도 가용성은 플랫폼별로 크게 다릅니다. macOS는 전혀 제공하지 않습니다 — `powermetrics`가 root를 요구하고 그 `smc` 샘플러는 Apple Silicon에 존재하지 않으며, IOKit SMC 센서는 셸에서 읽을 수 없습니다. Windows CPU 온도는 ACPI thermal zone으로 흔히 섀시 센서이고 상당수 OEM 펌웨어에는 구현되어 있지 않으며 다이 온도가 아니므로, 그대로 라벨링하고 색은 칠하지 않습니다. Windows에는 DIMM 온도 인터페이스가 아예 없습니다. Linux의 DIMM 라벨은 SPD i2c 주소(`DIMM 0x18`)여서 물리 슬롯을 알려주지 않습니다. `drivetemp`는 SMART를 폴링하므로 회전 디스크를 계속 깨워둘 수 있습니다(`rmmod drivetemp`로 해제). 1~150 °C를 벗어난 판독값은 미초기화 센서의 산출물로 보아 버리며, 그 결과 실제 0 °C 판독도 함께 버려집니다
- LLM 런타임 모니터링은 엔드포인트 기반 읽기 전용입니다. 모델 다운로드·삭제·실행·종료, 서버 재시작, 추론 요청을 하지 않습니다. 따라서 Ollama에는 요청 수·대기열·TTFT·tokens/s 자체가 없고, vLLM 지표는 버전에 따라 달라지며 서버가 노출하지 않는 값은 `0`이 아니라 *지원하지 않음*으로 표시합니다
- LLM 시계열은 최근 1시간 분량을 메모리에만 보관하며 디스크에 쓰지 않으므로 재시작하면 비어 있습니다
- SSH 터널 LLM 인스턴스는 호스트 키가 먼저 신뢰되어 있어야 합니다(**Test connection** 또는 해당 세션을 터미널로 한 번 접속). 백그라운드 폴러는 지문 프롬프트를 띄울 수 없기 때문입니다. 포워딩된 loopback 포트는 앱이 켜져 있는 동안 같은 PC의 아무 프로세스나 접근할 수 있습니다 — 손으로 돌리는 `ssh -L`과 같은 수준의 노출입니다. `https`는 인증서가 `127.0.0.1`로 검증되므로 터널링할 수 없습니다
- macOS 설치 파일은 현재 Apple Silicon 전용 (Intel Mac은 소스 빌드 필요)

이슈와 풀 리퀘스트를 환영합니다 — 제출 전에 위의 테스트를 실행해 주세요.

## 라이선스

[PolyForm Noncommercial 1.0.0](./LICENSE) © GpuTerm contributors. **개인 및 비상업적 용도로는 무료이며, 상업적 이용은 허용되지 않습니다** — 자세한 내용은 [라이선스](./LICENSE)를 참고하시거나 상업용 라이선스는 메인테이너에게 문의하세요. [Tauri](https://tauri.app), [React](https://react.dev), [xterm.js](https://xtermjs.org), [ssh2](https://crates.io/crates/ssh2)로 만들어졌으며, 이 서드파티 구성요소들은 각자의 (오픈소스) 라이선스를 따릅니다.
