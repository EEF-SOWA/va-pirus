# VA Pirus 연구: DSP와 GUI/UX 개선 (2026-11-24)

질문: va-pirus의 DSP(하드 싱크, FM, BLEP, 래더 필터)와 GUI/UX(egui 에디터, 노브 제스처, DAW 동작)를 개선할 데 도움이 되는 연구는 무엇인가. 레인: web, search, community, academic, codebase, sites, local-work.

다른 에이전트가 기계 판독용으로 읽을 때는 `research-dsp-gui-2026-11-24.agent.json`을 사용해라. 스키마 `va-pirus-research-v1`이고, 주장·근거·권고·충돌 해소가 구조화돼 있다.

## 답변

- **DSP에서 새로 도입할 큰 알고리즘은 없다.** 4점 B-spline BLEP(`src/dsp.rs:25-30`), 리셋 지점까지 보정한 하드 싱크(`src/dsp.rs:79-121`), ZDF/TPT 래더와 Newton 보정(`src/dsp.rs:344`)은 전부 1차 문헌과 일치한다. 남은 일은 구현 추가가 아니라 **검증 보강**이다. 현재 `alias_db`(`src/dsp.rs:1398`)는 alias만 재므로 “고역을 깎아 alias 수치를 낮춘” 구현을 잡지 못한다. 하모닉 2~16의 1/n 편차를 같은 테이블에 붙여라.
- **선택적 개선은 두 가지뿐이다.** 하드 싱크의 기울기 불연속에 BLAMP를 쓰는 방법(단일 블로그 근거, 비용 있음)과 TZFM을 위해 음수 주파수를 허용하는 방법(제조사 포럼 근거)이 있다. 후자는 지금 FM 깊이를 0..2로 제한한 설계와 충돌하므로, 음수 위상 처리와 BLEP 재설계를 함께 할 때만 검토하라.
- **GUI의 제스처 기반은 이미 충분하다.** 드래그, Shift+미세조정, 더블클릭 리셋, `ParamSetter::begin_set_parameter`/`end_set_parameter` 자동화 브래킷, hover 도움말, 33 ms 리페인트 게이팅이 모두 코드에 있다. 다음 가성비는 **레이아웃 상한 테스트**, 휠 미세조정, 우클릭 컨텍스트 메뉴, G4/G5 호스트 검증 순서다.
- **즉시 할 일:** 1040x612 패널이 넘치면 실패하는 headless egui 테스트 1개를 추가하는 것이다. Osc2 행에 노브가 8개로 늘어난 지금 가장 현실적인 회귀 위험이다.

## 상세

### DSP

- **BLEP는 불연속 지점에만 residual을 더하는 방식이다.** 4차 BLEP는 Välimäki 2012의 인지 청각 모델에서 피아노 전역에서 alias-free로 분류됐고, Faust `oscillators.lib`도 같은 원칙을 쓴다. 프로젝트는 `blep4`를 saw(`src/dsp.rs:45-56`), pulse(`:59-76`), 싱크 리셋(`:79-121`)에 적용 중이다. [academic + web + codebase; 확인됨](https://doi.org/10.1121/1.3651227), [Faust](https://faustdoc.grame.fr/manual/sources/#band-limited-oscillators)
- **alias 수치만 보는 테스트는 속일 수 있다.** 로컬 측정 기록에 따르면 4점 PolyBLEP에 `dt`를 두 배로 넣으면 8.4 kHz alias는 -58 dB로 좋아 보이지만 H2가 2 kHz에서 3.7 dB, 8.4 kHz에서 40 dB 떨어졌다. 즉 고역을 지운 것이지 보정이 개선된 게 아니다. 이상적인 step residual 표(Kaiser beta=8)는 -89.5 dB까지 갔지만 16보이스 8언ison 최고음 CPU가 45.5%→58.2%로 올랐다. [local 단일 출처](../../audio-rs-check/knowledge/dsp-patterns/band-limited-oscillator-harmonic-baseline.md:25-66)
- **하드 싱크는 리셋 순간의 파형 단계 차이를 보정해야 한다.** Brandt 2001과 Roth 2026이 같은 원리를 설명하고, Faust `hs_phasor~`도 리셋 시 오프셋을 더한다. 프로젝트의 `saw_sync`/`pulse_sync`는 리셋 비율 `dm`에서 `step(dm, -2*ts)`를 호출해 이를 수행한다. [academic](https://www.dafx.de/paper-archive/2001/brandt.pdf), [web/Faust](https://faustdoc.grame.fr/manual/sources/#phase-distortion-and-hard-sync-oscillators), [codebase](../src/dsp.rs:79-121)
- **BLAMP는 싱크의 기울기 불연속에 대한 선택지다.** 하드 싱크는 값 자체뿐 아니라 기울기도 끊기므로 2차 보정이 필요할 수 있다는 주장이 있다(단일 블로그, 구현 예시 있음). 검증된 이득 수치가 없으므로 현재 BLEP를 교체할 근거는 없다. [web 단일 출처](https://tonaluxblog.com/digital-oscillators-antialiasing-algorithms-polyblep-blamp/)
- **FM 깊이 제한은 문헌상 공백과 맞닿아 있다.** academic 레인은 “위상 스텝 변조 + 영점 교차 처리”에 대한 동료 검토 논문을 찾지 못했다. Arturia 포럼의 TZFM 논의는 음수 주파수를 적분해 위상을 되돌리는 방식이지만, 현재 BLEP와 리셋 계산은 `dt > 0`을 전제한다. [web 단일 출처, 포럼](https://forum.arturia.com/index.php?topic=94996.0)
- **래더는 이미 문헌의 권장 조합이다.** D'Angelo 2014의 TPT 구조, Ducceschi 2022의 solver 분석, Mystran의 선형화 경로가 프로젝트의 ZDF + Newton/linearised OTA와 같은 방향이다. 추가 이득은 4x 오버샘플링과 스테이지 tanh의 ADAA인데, 전자는 이미 들어가 있고 후자는 아직 입력 클립에만 적용됐다. [academic](https://www.dafx.de/paper-archive/2014/papers/DaFX14_41.pdf), [web/Csound](https://csound.com/docs/manual/diode_ladder.html), [codebase](../src/dsp.rs:344), [기존 프로젝트 연구](research-analog-emulation.md:6-9)
- **오버샘플링 기준은 이미 정리돼 있다.** 4차 BLEP의 광대역 이득은 Välimäki 2012 DOI로 확인되고, Huovilainen 2004는 래더에 2x를 요구한다. 프로젝트의 60 kHz 미만 4x 전략은 이전 연구 노트에서 이미 같은 방향으로 정리됐다. [academic](https://doi.org/10.1121/1.3651227), [기존 프로젝트 연구](research-analog-emulation.md:7,13)

### GUI/UX

- **리페인트는 이미 게이팅된다.** nice-plug-egui의 `RepaintNotifier`가 권장 경로이고, 프로젝트는 미터 값이 움직일 때만 `request_repaint_after(33 ms)`를 호출한다(`src/editor.rs:245`). 목적은 같다. [web 공식 문서](https://docs.rs/nice-plug-egui/latest/nice_plug_egui/struct.EguiEditorState.html), [codebase](../src/editor.rs:245)
- **자동화 제스처 관련 충돌은 코드로 해소됐다.** web 레인은 nice-plug 0.4.2에 begin/end gesture 메서드가 없다고 봤지만, 프로젝트는 `ParamSetter::begin_set_parameter`/`end_set_parameter`를 노브·슬라이더·세그먼트에서 실제로 호출한다(`src/editor.rs:465,485,500,502,792,794`). web 주장은 틀렸다. CLAP의 observe/gesture 이벤트는 프레임워크가 낸다. [codebase](../src/editor.rs:465-502), [web/CLAP](https://github.com/free-audio/clap/blob/main/include/clap/ext/params.h)
- **노브 UX 개선 후보는 휠 미세조정과 우클릭 메뉴다.** 200px 드래그 범위, Shift 미세조정, 휠 조정, 우클릭 “fine adjust / default” 메뉴가 권장된다. 프로젝트는 드래그와 Shift는 있지만 휠·우클릭은 없다. [search 단일 출처](https://d-demmelmeier.com/blog/knob-ux-design/)
- **레이아웃 상한 테스트가 빠져 있다.** 현재 `gui_layout_covers_all_params`(`src/lib.rs:1428-1440`)는 파라미터 ID만 검사한다. 다른 프로젝트의 `layout_fits_the_minimum_window`처럼 고정 패널 안에 내용이 들어가는지 실패하는 테스트를 붙이면, Osc2 행 8노브 같은 밀도 변경을 잡을 수 있다. [local 단일 출처](../../triads-compu/docs/evidence/ableton-load-2026-11-18.md:55-61), [codebase](../src/lib.rs:1428)
- **접근성은 절반이다.** `Response::widget_info`가 노브·슬라이더·세그먼트에 있어 스크린 리더 라벨은 제공된다. 키보드 포커스 순회는 확인되지 않았고, GUI roadmap의 G5 범위에 남아 있다. [codebase](../src/editor.rs:544,689,788), [로컬 문서](gui-roadmap.md:27)
- **G4/G5가 아직 미완이다.** 100/125/150% 스케일 저장과 Live 12 VST3 20회 열기/닫기, 자동화 이동, idle CPU 검증이 남았다. [codebase](gui-roadmap.md:3,54-55)

## 코드베이스 매핑

| 필요 | 상태 | 위치 / 조치 |
|---|---|---|
| 4점 BLEP, 싱크 리셋 보정 | 있음 | `src/dsp.rs:25-30`, `:79-121` |
| ZDF 래더 + Newton/선형화 | 있음 | `src/dsp.rs:331-358`, `:433` |
| FM 깊이 0..2 제한 | 있음(2026-11-24) | `src/lib.rs:884-891`; TZFM은 재설계 필요 |
| alias + 하모닉 편차 동시 측정 | 없음 | `src/dsp.rs:1398`에 H2~H16 편차 컬럼 추가 |
| BLAMP 기울기 보정 | 없음 | 단일 출처; 이득 수치 확인 전에는 보류 |
| 제스처·자동화 브래킷·hover | 있음 | `src/editor.rs:465-502`, `:544`, `:786-823` |
| 리페인트 게이팅 | 있음 | `src/editor.rs:245` |
| 레이아웃 상한(headless) 테스트 | 없음 | `src/lib.rs:1428` 옆에 1040x612 경계 테스트 추가 |
| 휠 미세조정 / 우클릭 메뉴 | 없음 | `draw_knob` 근처, 단일 출처라 우선순위 낮음 |
| 키보드 포커스 순회 | 미확인 | `Sense::click_and_drag`만 확인됨 |
| G4 스케일, G5 호스트 검증 | 없음 | `docs/gui-roadmap.md:54-55` |

## 레인 상태

| 레인 | 상태 | 메모 |
|---|---|---|
| web | ok | DSP 1차 문헌 및 공식 egui/CLAP 문서 확보 |
| search | ok | GitHub 이슈 2건, 노브 UX 블로그; 커뮤니티 검증은 약함 |
| community | partial | HN 1건, GitHub 2건; Reddit 아카이브 422, X/Mastodon 미수집 |
| academic | ok | DAFx/JASA/Faust 1차 문헌 다수; FM 영점 교차 논문은 공백 |
| codebase | ok | `src/dsp.rs`, `src/lib.rs`, `src/editor.rs`, 문서 전부 확인 |
| sites | ok | GitHub 이슈/PR과 한국 블로그·나무위키 제목까지 수집, 대부분 노이즈 |
| local-work | partial | `local_search.py`가 `rg` 미설치로 실패, Grep으로 대체; 기존 연구 노드 확인 |

## 미커버

- DAFx 2020 지수 FM의 DC 보정 논문 전문(web 레인이 링크만 확보, 미열람).
- 위상 스텝 FM에서 음수 주파수/영점 교차를 다룬 동료 검토 논문.
- nice-plug-egui 0.6의 headless 레이아웃 경계 테스트 공식 패턴.
- Reddit/X/Mastodon 직접 검색(rate limit), browser/Threads(세션 미설정), 중국 커뮤니티(bilibili/小红书 미로그인).
- 호스트 청취와 화면 확인: 이 보고서는 코드와 문헌만 근거로 한다.
