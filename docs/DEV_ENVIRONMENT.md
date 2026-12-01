# 開発環境と検証の手順

このリポジトリを触るセッション(特にサンドボックス上の Claude)向け。**サンドボックスはセッションごとに消える**ので、必要なものは毎回作り直す。以下は実際に動いた手順。

## 1. サンドボックスの制約

- ネットワークは許可リストのみ: `github.com` `api.github.com` `codeload.github.com` `raw.githubusercontent.com` `release-assets.githubusercontent.com`、`registry.npmjs.org` `npmjs.org`、`pypi.org` `files.pythonhosted.org`、`crates.io` `static.crates.io` `index.crates.io`、**`conda.anaconda.org`**、`archive.ubuntu.com` `security.ubuntu.com`。
- **無い(遮断されている)もの**: `static.rust-lang.org`(rustup)、`micro.mamba.pm`、`cdn.playwright.dev`(Playwright のブラウザ)、`api.anaconda.org`。CI のログ本文のダウンロード先(別ドメインへのリダイレクト)も取れない。
- apt の `rustc` / `cargo` は **1.75** で、wasm32 の標準ライブラリが無い(`libstd-rust-dev-wasm32` は候補なし)。新しい wasm-bindgen もビルドできない。→ §3 の conda-forge を使う。
- ブラウザは入っていない。→ §4 の conda-forge の Firefox を使う。
- 長いコマンドはツールのタイムアウトで切れる。**常駐させたいプロセス(静的サーバー、長い検証)は `subprocess.Popen(..., start_new_session=True)` でデタッチして、ログをファイルに出し、あとで見る。** 1 つのコマンドで `pkill` とバックグラウンド起動を混ぜると、ツールごと落ちることがある。

## 2. ネイティブの Rust(コアのテストだけなら、これで足りる)

```sh
apt-get update && apt-get install -y rustc cargo cmake g++     # 1.75 系
cargo test -p vt2umora-core                                     # 113 件、約 35 秒
cargo run --release -p vt2umora-core --example build_bank -- vcv builtin /tmp/vcv.zip 10   # 10 行の連続音音源
cargo run --release -p vt2umora-core --example bench            # 形状計算と音響の時間の内訳
```
注意: 出力を `| head` で切ると `println!` の panic で「Aborted」になる(バグではない)。`cargo test` のフィルタは 1 つだけ。

## 3. Wasm の検証用ツールチェーン(conda-forge から。モダンな Rust 1.100 + wasm32 + wasm-pack)

```sh
cd /tmp
curl -s -o mm.tar.bz2 https://conda.anaconda.org/conda-forge/linux-64/micromamba-2.10.0-0.tar.bz2   # 版は変わりうる
mkdir -p mm && tar -xjf mm.tar.bz2 -C mm bin/micromamba
export MAMBA_ROOT_PREFIX=/opt/mamba
/tmp/mm/bin/micromamba create -y -q -p /opt/rs -c conda-forge rust rust-std-wasm32-unknown-unknown wasm-pack binaryen
export PATH=/opt/rs/bin:$PATH CARGO_TARGET_DIR=/tmp/target-wasm      # apt の cargo より先に。ターゲットは別ディレクトリ
cd web && npm ci && npm run build      # wasm-pack(初回は wasm-bindgen-cli の取得込みで 4 分前後) → tsc → vite
```
- micromamba の版は、`https://conda.anaconda.org/conda-forge/linux-64/current_repodata.json.zst`(約 11 MB)を `pip install --break-system-packages zstandard` で展開して `micromamba` `rust` などを探すと分かる。
- Node で Wasm を試す(ブラウザなしの高速確認): `wasm-pack build crates/wasm --target nodejs --release --out-dir /tmp/pkg-node --out-name vt2umora_wasm` → `node -e "const w=require('/tmp/pkg-node/vt2umora_wasm.js'); ..."`。`Engine` / `BatchConfig` / `ConsonantModel` などが直接呼べる。例: 8 モーラ行のレンダリングは Node(V8)で約 1.7 秒。
- `Cargo.lock` はコミットしていない。CI は stable の Rust で、wasm-pack が合う wasm-bindgen を取る。

## 4. 実ブラウザでの検証(Firefox + Selenium)

```sh
export MAMBA_ROOT_PREFIX=/opt/mamba
/tmp/mm/bin/micromamba create -y -q -p /opt/ff -c conda-forge firefox geckodriver     # Firefox 161 など
pip install --break-system-packages selenium
cd /home/claude/VocalTract2UMora/web && npm run build                                  # dist を作る
python3 -c "import subprocess,sys; subprocess.Popen([sys.executable,'tools/browser/serve.py'], stdout=open('/tmp/serve.log','w'), stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, start_new_session=True)"   # リポジトリのルートで。8766 番
cd tools/browser && python3 check_scrub.py            # ほか check_consonant.py / check_geometry.py / check_export.py
```
- `tools/browser/` のスクリプトは、環境変数 `FIREFOX`(既定 `/opt/ff/bin/firefox`)、`GECKODRIVER`、`BASE`(既定 `http://localhost:8766`)で場所を変えられる。画面ごとに、期待する値を出力する。スクリーンショットは `/tmp/*.png`(`view` ツールで見られる)。
- `check_export.py full [single|vcv|cvvc]` は内蔵リスト全 145 行を生成する(2 コアで約 8 分)。進捗が出る。
- **静的サーバーは COOP/COEP ヘッダーと `.wasm` の MIME タイプが必要**(`serve.py` が付ける)。Python 標準の `http.server` だけだと、ページがクロスオリジン分離されず、`coi-serviceworker` の再読み込みで Selenium が「Reached error page」になることがある。
- ミニファイされたスタックトレースは読めない。原因調査は `npx vite build --minify false` で。
- **見た目の確認はスクリーンショットで**(ウィンドウ幅 1200 前後)。**モバイル幅(〜768 px のドロワー)は Selenium でも `set_window_size(390, 800)` で確認できるが、オーナーの Android 実機(Via)での確認が最終**。
- CI には、同じ種類の確認を Chromium(Playwright)で入れてある(`web/tests/smoke.mjs`)。ローカルでは Playwright のブラウザが取れないので、CI で確認する。

## 5. VTL の基準データを作り直す(ネイティブ C++)

移植の正しさは、VTL(`TUD-STKS/VocalTractLabBackend-dev`、GPL-3.0)を `g++` でビルドして中間値・最終値を書き出して比較して保証している。基準データは `crates/core/tests/data/` にコミット済みなので、**移植を変えない限り作り直す必要はない**。
```sh
git clone https://github.com/TUD-STKS/VocalTractLabBackend-dev /tmp/vtlsrc
mkdir -p /tmp/vtlref && cd /tmp/vtlref && cp <repo>/tools/vtl_reference/*.cpp .
SRC=/tmp/vtlsrc/src/VocalTractLabBackend; INC=/tmp/vtlsrc/include
g++ -O1 -std=c++17 -D_USE_MATH_DEFINES -w -I$INC dump.cpp $SRC/*.cpp -o dump
./dump /tmp/vtlsrc/resources/JD3.speaker > vtl_tubes.txt      # 全 69 形状の面積関数と鼻腔(N 行)
```
`dump_surf.cpp`(全 32 表面)、`dump_ctx.cpp`(母音座標と子音形状)、`dump_score.cpp`(スコアの曲線)も同様。**`VocalTract` / `Tube` は巨大でスタックに載らない(`new` でヒープに確保)**。VTL のソースを読むときは、コメント行と空行を除いて行範囲を出す補助スクリプトが便利(ドイツ語コメントは UTF-8 ではないので `latin-1` で読む):
```python
import re,sys
f,a,b=sys.argv[1],int(sys.argv[2]),int(sys.argv[3])
t=open(f,'rb').read().decode('latin-1').split('\n')
for i in range(a-1,b):
    s=re.sub(r'\s*//.*$','',t[i]).rstrip()
    if s.strip(): print(f"{i+1}: {s}")
```
(例: `TdsModel.cpp` 2090–2222 行が calcMatrix の分岐、`Tube.cpp` 171–250 が鼻腔。)

## 6. 計測値(参考。環境依存)

| 項目 | 値 |
|---|---|
| 8 モーラの行(音声 約 4 秒)のレンダリング | ネイティブ(release、形状ストライド 2)約 1.6 秒 / Node(V8)約 1.7 秒 / Firefox のワーカー 1 本 約 5 秒(2 コアのサンドボックス) |
| 内蔵リスト全 145 行(連続音) | Firefox、ワーカー 2 本で 7 分 38 秒(oto 948 件、WAV 145 本、ZIP 46 MB) |
| 形状計算 `calculate_all` | 1.7 ms / ステップ(400 ステップ/秒 = 音声 1 秒あたり 0.67 秒)。うち `calc_cross_sections` が 75% |
| 音響 `set_tube` + `step` | 約 5.7 µs / サンプル(音声 1 秒あたり 0.25 秒) |
| スクラブのレンダリング(形状ストライド 1、フレーム記録) | 音声 2 秒で、ネイティブ 約 4 秒 / Firefox 約 5 秒 |
| Wasm | 約 510 KB(release) |

速度を変えたら、`--example bench` と、`a_coarser_geometry_step_keeps_the_oto_and_the_level`(oto のずれ)の両方を見ること。
