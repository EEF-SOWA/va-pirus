# VA Pirus

**한국어** | [English](README.en.md)

VA Pirus는 트랜스 리드, 플럭, 패드, 베이스를 위해 EON Audio가 제작한 16보이스 버추얼 아날로그 신시사이저입니다. 7-saw 슈퍼소(supersaw)와 새추레이션이 적용된 4폴 래더 필터(4-pole ladder filter)를 결합하고, 코러스, 템포 동기화 딜레이, 리버브를 더했습니다. Rust로 작성되었으며 VST3와 CLAP 포맷으로 빌드됩니다.

![VA Pirus 패널](docs/va-pirus-ui.png)

*Hyper Lead 프리셋과 샘플 미터 레벨을 적용해 플러그인 자체 UI 코드로 오프스크린 렌더링한 이미지입니다.*

## 다운로드

**[최신 릴리스 받기](https://github.com/EEF-SOWA/va-pirus/releases/latest)**

- **macOS**(Apple silicon): `VA-Pirus-macOS.zip` (VST3, CLAP). `.vst3`는 `~/Library/Audio/Plug-Ins/VST3/`, `.clap`은 `~/Library/Audio/Plug-Ins/CLAP/`에 복사하세요.
- **Windows x64**: `VA-Pirus-Windows-x64.zip`. `.vst3`는 `C:\Program Files\Common Files\VST3\`, `.clap`은 `C:\Program Files\Common Files\CLAP\`에 복사하세요. 아직 Windows 호스트에서 테스트하지 않았습니다.

macOS 빌드는 ad-hoc 서명만 되어 있고 공증되지 않아 처음에 차단될 수 있습니다. 해결 방법과 전체 설치 경로는 ZIP 안의 `INSTALL.txt`를 참고하세요.

## 지원 포맷 및 요구 사항

- VST3 및 CLAP 악기(스테레오 출력). AU, AAX, 스탠드얼론 빌드는 제공하지 않습니다.
- macOS 유니버설(`arm64` 및 `x86_64`) 빌드를 지원합니다. 배포 ZIP은 `arm64` 전용이며, Intel Mac에서는 소스에서 빌드하세요. Linux x86_64에서도 컴파일 및 테스트가 통과하지만, Linux나 Windows 빌드를 실제 호스트에서 테스트한 적은 없습니다.
- 44.1, 48, 96, 192 kHz에서 렌더링 테스트를 수행했습니다.

## 신호 흐름

```text
Osc 1 + Osc 2 + sub + noise → low cut → ladder filter → amp envelope   (per voice, stereo)
  → voice sum → decimation → LFO gate → chorus → delay → reverb → output
```

- **오실레이터(Oscillators)**: 4포인트 B-스플라인 BLEP을 사용하는 supersaw(7 saws), saw, pulse 파형을 제공합니다. Osc 2는 하드 싱크(hard sync), Osc 1로부터의 FM, 또는 두 번째 supersaw를 추가할 수 있습니다. 단위 테스트를 통해 최대 5 kHz 기본파 기준 20 kHz 이하의 에일리어싱을 −75 dB 미만으로 유지합니다.
- **필터(Filter)**: 6 dB/oct 로우 컷(low cut) 이후, 모든 단에서 새추레이션이 일어나며 1회의 Newton 스텝으로 정밀도를 높인 4폴 TPT 래더 필터를 거칩니다. 래더 각 탭의 조합으로 로우패스, 밴드패스, 하이패스, 노치 응답을 만듭니다.
- **오버샘플링**: 보이스 처리는 44.1/48 kHz에서 4x, 그보다 높은 샘플레이트에서는 2x로 동작합니다.
- **레이턴시**: 3샘플이며 호스트에 보고됩니다.
- **이펙트(Effects)**: BBD 스타일 코러스, 템포 동기화 스테레오/핑퐁 딜레이, 8라인 Hadamard 피드백 딜레이 네트워크(FDN) 리버브를 내장합니다. 딜레이와 리버브는 Mix가 0이고 잔향(tail)이 무음일 때 연산을 건너뜁니다.
- **오디오 스레드**: `process()` 내부에서 메모리 할당, 락, I/O를 수행하지 않습니다. 디버그 빌드에서는 nice-plug의 `assert_process_allocs`로 할당 여부를 검사합니다.

## 컨트롤

총 56개 파라미터가 단일 패널에 배치되어 있으며 모두 오토메이션을 지원합니다.

| 모듈 | 컨트롤 | 기능 |
|---|---|---|
| Top bar | Preset, mood, Chorus, Output, peak meter | 30개 팩토리 프리셋 로드, 패널 색상 전환, 코러스 및 출력 레벨 조절. **CLIP** 표시등은 오버 발생 후 클릭할 때까지 점등 유지 |
| Oscillators | Wave, Detune, Mix, Spread, Level | Osc 1 및 7-saw 스택 형태 설정. 선레이(sun-ray) 디스플레이가 Detune, Spread, Mix에 연동 |
| Osc 2 and mixer | Wave, Sync, Semi, Fine, FM, PW, Level, Sub, Noise, Drift | 두 번째 오실레이터(Level 0일 때 비활성), 서브, 노이즈 및 아날로그 스타일 드리프트 |
| Filter | Cutoff, Resonance, Mode, Slope, Env Depth, Key Follow, Vel > Cut, Drive, Low Cut, Bass Keep | 래더 필터. 커브 그래프는 현재 설정의 선형 주파수 응답을 표시 |
| Filter Env / Amp Env | Attack, Decay, Sustain, Release | 각각 필터 Cutoff 스윕과 음량 엔벨로프를 제어 |
| LFO | Shape, Sync, Rate, Pitch, Cutoff, PWM, Gate | 프리 러닝 또는 호스트 마디(bar) 동기화. Square 파형을 1/16, Gate 100%로 설정하면 트랜스 게이트로 동작 |
| Play | Poly / Mono Legato, Glide, Amp Vel, Bend Range, Mod Vibrato | 보이스 모드 및 연주 표현 응답 |
| Delay | Time (1/16 to 1/2D), Mode, Mix, Feedback, Tone | 템포 동기화 에코. Mix 0일 때 비활성 |
| Reverb | Mix, Decay, Tone, Pre-Delay | 0.2 ~ 12초 범위의 알고리드믹 리버브. Mix 0일 때 비활성 |

컨트롤을 수직으로 드래그해 조절하며, Shift 키로 미세 조절, 더블클릭으로 기본값 초기화가 가능합니다. Tab 키로 컨트롤 간 이동하고 방향키로 포커스된 값을 조절할 수 있으며, 하단 도움말 바에 포인터 아래 컨트롤의 설명이 표시됩니다. 서스테인 페달(CC 64), 피치 벤드, 모듈레이션 휠을 지원합니다.

## 빌드 및 테스트

안정(stable) Rust 툴체인이 필요합니다. Linux에서는 X11 및 OpenGL 개발 라이브러리도 필요합니다.

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo xtask bundle-universal va_pirus --release   # macOS, arm64 + x86_64
cargo xtask bundle va_pirus --release             # 현재 아키텍처 전용
```

번들은 `target/bundled`에 생성됩니다. macOS에 VST3를 설치할 때는 기존 번들을 먼저 삭제해야 합니다. 기존 번들 위에 `cp -R`을 실행하면 새 번들이 내부에 중첩 복사되어 호스트가 오류 없이 플러그인을 건너뛰게 됩니다.

```sh
rm -rf ~/Library/Audio/Plug-Ins/VST3/"VA Pirus.vst3"
cp -R "target/bundled/VA Pirus.vst3" ~/Library/Audio/Plug-Ins/VST3/
```

포맷 검증:

```sh
pluginval --strictness-level 10 --validate "target/bundled/VA Pirus.vst3"
clap-validator validate --only-failed "target/bundled/VA Pirus.clap"
```

선택적 렌더 명령:

```sh
# 패널 이미지 생성 (창 및 GPU 불필요)
cargo test --lib render_ui -- --ignored && python3 tools/topng.py target/ui
# 모든 팩토리 프리셋을 WAV로 렌더링 (NumPy 필요)
cargo test --release --lib render_factory -- --ignored && python3 tools/towav.py target/ab/presets
```

`docs/va-pirus-ui.png`는 `target/ui/panel-2x.png`의 사본입니다.

## 검증 현황

| 게이트 | 결과 | 리비전 |
|---|---|---|
| `cargo test` (DSP, `process()` 통합, UI 레이아웃) | 69 passed, 0 failed, 2 ignored (선택적 렌더 테스트) | 현재, macOS arm64 & Linux x86_64 |
| `cargo clippy --all-targets -- -D warnings` | No warnings | 현재, macOS arm64 & Linux x86_64 |
| `pluginval` strictness 10, VST3 | Passed | 현재, macOS arm64 |
| `clap-validator` | 36 passed, 0 failed, 8 skipped | 현재, macOS arm64 |
| Ableton Live 12.4 (VST3) | Loads, plays, restores state | 2026-11-17, 이펙트 추가 및 패널 리디자인 이전 |

현재 리비전은 아직 DAW에서 열거나 청음 테스트를 진행하지 않았습니다.

## 알려진 제한사항

- 창 크기는 1120 × 760으로 고정되어 있습니다.
- 사용자 프리셋 브라우저가 없으므로 커스텀 패치는 호스트 기능을 통해 저장해야 합니다.
- 빌드는 ad-hoc 서명만 되어 있고 공증(notarization)되지 않았습니다.
- 현재까지 확인된 호스트는 Ableton Live뿐입니다.

## 라이선스

VA Pirus는 ISC 라이선스를 따릅니다([LICENSE](LICENSE) 참고, `Cargo.toml`에도 명시).

포함된 Inter, JetBrains Mono, Space Grotesk 폰트는 SIL Open Font License 1.1을 따르며, 라이선스 전문은 `assets/fonts`에 있습니다.

VST는 Steinberg Media Technologies GmbH의 상표입니다.
