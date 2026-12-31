# 引き継ぎ資料 (次のセッションの Claude / 開発者へ)

最終更新: 2026-12-04。**最初にこのファイルを読むこと。** 続けて読む順番:
`docs/ARCHITECTURE.md`(構成)→ `docs/DEV_ENVIRONMENT.md`(環境の作り方・ブラウザ検証)→ `docs/UTAU_NOTES.md`(UTAU 界隈の慣習と、oto の決め方の根拠)→ `docs/PORT_PROGRESS.md` / `docs/VTL_NOTES.md`(VocalTractLab の移植の記録)。

リポジトリ: `arurion/VocalTract2UMora`(GPL-3.0-or-later)。公開ページ: https://arurion.github.io/VocalTract2UMora/(main へのマージで自動デプロイ)。

## 0. 一言で

調音物理モデリング(声門 + 声道 + 鼻腔の時間領域シミュレーション)で **UTAU 音源(WAV + oto.ini)をブラウザだけで自動生成**するツール。仕様の 5 機能は**すべて実装済みで、実ブラウザ(Firefox)で通しの動作を確認済み**。残っているのは「耳で聴いての調整」と、モデルの細部(副鼻腔など)、いくつかの記法・UI の拡張(§5)。

## 0.5 次のセッションの最初の 5 分

1. `git pull`(main)→ このファイルと `docs/DEV_ENVIRONMENT.md` を読む。**サンドボックスは空なので、必要な環境は作り直し**(Rust・wasm-pack・Firefox は conda-forge から。手順は `docs/DEV_ENVIRONMENT.md` §2〜§4。`tools/browser/` に検証スクリプトがある)。
2. **未処理の PR / Issue を見る**。**Gemini は Issue に `[PR提案]` として差分つきで提案を出してくる**(push できないため。§2b)。`GET /repos/arurion/VocalTract2UMora/pulls?state=open` と `/issues?state=open`。取り込みの手順と、過去に見つかった落とし穴は §2b。
3. オーナーに **PAT の revoke** を勧める(チャットに平文で出たものが複数ある)。新しいトークンが要る。
4. 優先順は §5。**聴感の確認はオーナーにしかできない**ので、生成した音源を渡して聴いてもらうよう頼むのが最優先。
5. 区切りごとに PR → CI 確認 → マージ → このファイルを更新。

## 1. 現状

| 要件 | 状態 | どこ |
|---|---|---|
| ① 声質エディタ | LF 声門波は参考プレビュー。**作る声の設計(発声 pressed〜breathy の補間・息漏れ・揺らぎ・かすれ・パルスの歪み)は合成に接続済み**で、スクラブと書き出しに効く。既定値は modal そのもので、既定の音は不変。プリセット4種、localStorage 保存。**聴感は未確認** | core `glottis.rs`(`VoiceDesign`)`gesture.rs` / web `voice-view.ts` `voice-store.ts` |
| ② 話者ジオメトリ(骨格エディタ) | 完成。**声道長・口腔の割合・鼻腔容積が音声合成に効く**(基準と同じ値、つまり `VocalTract::reference_geometry` の正確な値なら音は不変。画面表示の丸め値 16.8 cm は不変ではない)。話者ファイル(.speaker)の読み込み UI あり(#35)。**声門の静的パラメータの連動は PR #50(未マージ、聴感待ち)** | core `geometry.rs` `tube.rs`(`apply_geometry`)/ web `geometry-view.ts` `geometry-store.ts` |
| ③ 3 点コーナー母音補間(子音エディタ) | 完成。基準形状 /aCa/ /iCi/ /uCu/ の編集、母音三角形での補間、(子音 × 母音)の手動上書き、JSON 入出力、保存。**編集は音源生成とプレビューに効く** | core `consonant.rs` / wasm `ConsonantModel` / web `consonant-view.ts` |
| ④ スクラブ・プレビュー | 完成。矢状断面(舌と口蓋の接触を光らせる)、最小断面積(閉鎖の帯)、声門の開き、モーラの帯、再生 | core `render.rs` `batch.rs`(`render_preview`)/ web `scrub-view.ts` |
| ⑤ バッチ・oto.ini・ZIP | 完成。**単独音 / 連続音(VCV)/ CVVC / ハイブリッド** の 4 形式。ハイブリッドはくろ州式(あ・は・ら・ざ・じゃ行だけ連続音、他は CVVC)で、内蔵リストはその 76 行版が既定(連続音 145 行版も `lists::kurosu8_list` に残る)。リスト読み込み、ワーカー並列、進捗、oto プレビュー、ZIP | core `batch.rs` `oto.rs` `lists.rs` `zip.rs` / web `export-view.ts` `batch-runner.ts` `batch-worker.ts` |
| 鼻音・「ん」「ン」 | 完成(鼻腔 19 区間、TDS の分岐、n/m/ŋ/N の自動判定) | core `tube.rs` `tds.rs` `mora.rs` |
| 梨状窩・副鼻腔 | **実装済み(#37、2026-12 マージ)**。下咽頭に梨状窩 5 区間、鼻腔に副鼻腔 4 つ(ヘルムホルツ共鳴器)。音が変わる(母音のファイルで 4〜5.5 kHz がおよそ -7.5 dB)。オーナーは聴いて「改善している」と評価 | core `tube.rs` `tds.rs` |
| 日本語の記法 | 休符 `_`、小書き母音(てぃ つぁ ふぁ うぃ きぇ…)、ヴ行、ん、ー、拗音、**語尾の ASCII 子音と息 `R`**(#49。`…かんk` `…あR`。行末か休符の直前だけ。記号: sh ch ts ng hy / ky gy ny my ry by py / k g t d p b s z j f r h n m y w v N R)。**促音「っ」は未対応**(Issue #25) | core `kana.rs` |
| oto.ini の規則 | **右ブランクは UTAU の規則どおり(負値 = offset からの長さ)**(#41)。CVVC は tsuru / presamp に近づけた: 語頭 `- CV`、ん/ン の CV、イ段の VC を拗音化(`a ky`)、`hy` の二重化の修正(#44)。録音リストの形式(単独音/連続音/CVVC)を内容から自動判別(#38) | core `oto.rs` `batch.rs` |
| UI の追加 | `.speaker` 読み込み(#35)、モバイルのドロワー(#45)、f0 スライダー 65〜550 Hz と音名表示(#46)、ストリーミング ZIP(#48、メモリ削減は**未計測**) | web |

テスト: `cargo test -p vt2umora-core` → **121 件パス(約 35 秒。main、2026-12-04)**。CI(`.github/workflows/deploy.yml`): Rust テスト → wasm-pack → tsc → vite build → **実ブラウザのスモークテスト(Playwright + Chromium、`web/tests/smoke.mjs`)** → main では Pages にデプロイ。スモークテストは「全画面が開く」「子音の上書き」「スクラブで /k/ が 1 回閉鎖」「2 行の音源を生成して ZIP をダウンロード」まで確認する。

**聴感の確認は、#37(副鼻腔・梨状窩)についてだけオーナーが行った(「改善はなされている」)。ほかの変更(語尾子音・R、CVVC の `- CV`、f0 の高い声、子ども・女性のプリセット)は未確認**(§5-A)。**オーナーの Android 実機(Via ブラウザ)での新画面の確認も未実施**(特にドロワーの右スワイプ、ストリーミング ZIP のメモリ)。

## 2. 作業のしかた(オーナーの許可事項)

- オーナーは、ブランチ作成・push・PR・CI 確認・マージ・ブランチ削除を、**私の判断で進めてよい**と言っている(「何でもしてね」)。main への直接 push も許可済み(小さく安全な変更に限る)。
- 基本の流れ: `feat/...` ブランチ → push → PR(**base は必ず main**。過去に base が main でない PR をマージして内容が入らなかった事故がある)→ **CI の完了を API で見る**(`actions/runs?branch=...`)→ マージ(`merge_method: merge`)。CI の結果は必ず自分で確認して報告する。CI のログ本文は外部ドメインへのリダイレクトで取れない(ステップ名と成否は取れる)。失敗したら手元で再現する。
- GitHub の PAT: オーナーがチャットで渡す。コマンド内の環境変数 `GH_TOKEN` でだけ使い、**ファイル・git config・ログに残さない**。clone/push は `git -c http.extraHeader="Authorization: Basic $(printf 'x-access-token:%s' "$GH_TOKEN" | base64 -w0)"`、API は `Authorization: Bearer`。**チャットに平文で出た PAT が複数ある**。毎回、作業の区切りでオーナーに revoke を勧めること(権限が広い)。期限切れならオーナーに言う。
- 返信は**日本語**、簡潔に。不具合や自分のミスは隠さず報告する。**できていないこと(特に聴感)を、できたと言わない。**
- **UI は `/mnt/skills/plugins/tinted-glass-ui-philosophy/SKILL.md` に従う**(ライト基調、色付き半透明ガラスは枠のみ、Bento Grid 禁止、行で並べる、境界は光と影、ゼロ・レイアウトシフト、進捗は中身が見える表示、モバイルは右からのドロワー)。UI を作る前に必ず読み直す。実例は `web/src/style.css` と各 `*-view.ts`。
- **「可能な限り全てのブラウザで動く」が要件。** オーナーの Via(Android WebView)では `crossOriginIsolated=false` で `SharedArrayBuffer` が使えない(実機確認済み)。**`basic`(単一スレッド Wasm + Web Worker + postMessage)が基準**。並列化は「ワーカーを複数立てて 1 行ずつ処理」(SAB 不要)で実装済み。`web/src/capabilities.ts` が `threaded` / `basic` を判定する。
- 依存は軽く保つ(web は `vite` と `typescript` だけ。core は依存ゼロ)。重いライブラリは入れない。テスト用の Playwright は CI で `--no-save` インストールするだけ。

## 2b. 複数のエージェント(Claude と Gemini)で進めるとき

- **Gemini 用の限定トークン `MoraForGemini` が発行されている**(2026-12-31 期限)。権限: Contents = **読み取りのみ**、Issues / Pull requests / Actions = 読み書き、Commit statuses / Metadata = 読み取り。**トークンの値はここには書かない**(公開リポジトリ。ファイル・Issue・PR コメント・ログに値を出さない。GitHub のシークレット検知で自動失効する)。値はオーナーが Gemini に直接渡す。
- Contents が読み取りのみなので、**Gemini はブランチへ push できない**。Gemini の役割は、Issue での課題の起票・調査結果の報告、PR へのレビューコメント・提案(suggestion)、CI の確認。コードの変更が要るときは、Gemini が Issue/PR コメントで具体的な差分を示し、Claude(またはオーナー)が取り込む。Gemini にも push させたい場合は、オーナーが Contents の書き込み権限を付け直す(または fork から PR)。
- 取り決め: **1 PR = 1 テーマ**。タイトルの先頭に作成者を付ける(`[claude]` `[gemini]`)。同じファイルを触る作業が重なりそうなら、先に Issue にコメントして調整する。**base は必ず main**。マージの前に、CI が緑であること、他のエージェントのレビューコメントに未解決の指摘がないことを確認する。他のエージェントの PR を勝手に閉じたり、force push で書き換えたりしない。
- Issue のラベル案: `claude` `gemini` `needs-listening`(耳での確認が要る)`model`(モデルの細部)`notation`(記法)`ui`。タスクの一覧は §5 を Issue に起こして使うとよい。
- 引き継ぎ資料(このファイル)が**正**。変えたことは必ずここに反映する。矛盾する記述を見つけたら直す。

### Gemini の提案の取り込み手順(2026-12 に確立。#24〜#53 で実施)

1. Gemini は `[PR提案]` の Issue に差分(```diff)を書く。他の変更が先にマージされると、Gemini 自身が**コメントでリベース版を出し直す**ことが多い。**最新のコメントの diff を使う**(Issue 本文は古いことがある)。`git apply --check` で現在の main に当たるか見る。
2. 当たらなければ `git apply --reject` で、拒否されたハンクだけ手で直す(これまでは import 行・新規テストの挿入位置だけだった)。**テストモジュールの末尾に両方が新規テストを足して衝突した場合は両方残す。**
3. **Gemini の説明を鵜呑みにしない。自分で検証する**:
   - 「出力は変わらない」と言う変更は、`build_bank`(または実ブラウザの ZIP)で **main とバイト比較**する(§6)。比較元は**直前の main** で作り直す(間に音が変わるマージが入っていると、比較が成り立たない。実際に一度これで混乱した)。
   - UI の変更は、実ブラウザで操作して確かめ、**パッチなしの main で同じ検査が失敗することも確認**する(検査が空振りしていないことの確認。これで実際に 1 回、空振りの検査を直した)。
   - 主張と実装が一致するかを、**外部の一次情報**(tsuru のソースなど)で確かめる。
   - コミットに `Co-authored-by: Gemini <200291788+gemini-code-assist@users.noreply.github.com>` を付ける(オーナーの指示)。PR 本文には「検証したこと」と「**検証していないこと**」を分けて書く。
4. **音が変わる変更は、聴感の確認がとれるまで PR を開いたままにする**(公開ページに自動デプロイされるため)。聴き比べ用の ZIP(変更前・後)をオーナーに渡す。音が変わらないと確認できたものは、CI が緑ならマージしてよい。
5. マージ後は、元の Issue にコメントして閉じる(`state_reason: completed`)。ブランチも消す。

過去に見つかった、Gemini のパッチの問題(同じ種類の確認を続けること):
- **#27(話者ファイル UI)**: 子音ビューが `ConsonantModel` を起動時に 1 回だけ取得して使い回しており、話者を読み込むとストア側がそれを `free()` するため、**解放済みの Wasm オブジェクトを触って壊れた**。`tsc` では見つからない。修正と `tools/browser/check_speaker.py` を追加した(#35)。
- **#30(副鼻腔)**: テストが比較する VTL の実測値は Gemini の環境で得たもので、**こちらでは再現できていない**(VTL の `TdsModel` を直接呼ぶ道具がない)。PR にそう書いた。
- **#39(右ブランク)**: Gemini が正しかった(tsuru のソースで確認)。それまでの main の oto.ini が誤っていた。

**自分の誤りも記録しておく**(同じことを繰り返さない): 検証結果を確認する前に PR 本文へ「バイト一致」と書いてしまい(#50)、後で訂正した。原因は、比較に使った「16.8 cm」が丸め値だったこと(実際は 16.785 cm)。**確認してから書く。**

## 3. コードの地図

### 3.1 `crates/core/src/`(依存ゼロの純 Rust)

音の流れ: `speaker`(話者ファイル)→ `vocal_tract`(19 個の調音パラメータ → 面積関数)→ `tube` → `tds`(時間領域の音響シミュレーション)+ `glottis`(声帯)+ `synth`(合成ループ)。時間方向は `gesture`(スコア → パラメータ曲線)と `render`(スコアを音とトレースに)。その上に `mora`(日本語モーラ → スコア)、`oto`(事象検出 → oto の値)、`batch`(行の合成と音源の組み立て)。

| ファイル | 役割 |
|---|---|
| `lf.rs` `fft.rs` | LF 声門波、声質プレビュー |
| `geometry.rs` | 話者スカラー(声道長・口腔の割合・鼻腔容積)と範囲 |
| `xml.rs` `speaker.rs` | 最小 XML パーサーと `.speaker` 読み込み(解剖、19 パラメータ、69 形状、声帯形状) |
| `geom.rs` `splines.rs` `surface.rs` | VTL の Geometry / Splines / Surface の移植 |
| `vocal_tract.rs` | VTL の VocalTract の移植(約 1,900 行)。全 69 形状の面積関数がネイティブ VTL と最悪 5e-10 で一致。`reference_geometry`(話者の中立形から測った基準)と `geometry`(目標)を持ち、`get_tube` の最後で `Tube::apply_geometry` を適用 |
| `consonant.rs` | 母音三角形への写像、3 形状の補間、(子音, 母音)ごとの手動上書き(`ConsonantEditor`)。編集状態のテキスト直列化 `to_text` / `apply_text` |
| `gesture.rs` | ジェスチャスコア → 5 次臨界減衰のパラメータ曲線(VTL と最悪 5e-10 で一致) |
| `tube.rs` | 管モデル(口腔系 65 区間 + 鼻腔 19 区間 `nose`)、軟口蓋の開口、**`apply_geometry`(骨格エディタの値で管を拡縮)** |
| `tds.rs` | TDS ソルバー。84 区間 + 放射電流 4 本 = 88 電流。咽頭末端で口と鼻に**分岐**、口と鼻孔の 2 か所で放射。疎コレスキー(最小フィルイン順) |
| `glottis.rs` `iir.rs` `synth.rs` | 声帯(GeometricGlottis)、チェビシェフ、合成ループ |
| `render.rs` | スコア → 音 + トレース(最小断面積・声門・肺圧)+ 矢状断面フレーム(`geometry_frame`)。`geometry_stride`(形状を計算する時間刻み)、パラメータ変化が 1e-6 未満なら管を再利用、`speaker_geometry` |
| `mora.rs` | 日本語子音の表、モーラ列 → スコア。`MoraItem`(`moraic` = ん、休符)、`moraic_nasal_symbol`(ん の同化)、`MoraOptions`(f0・圧力・母音の長さ・ん の長さ・休符の長さ) |
| `oto.rs` | 事象検出(音の開始・解放・声帯振動の開始・母音の開始・**前の音の終わり** `vowel_end_s`)と oto の算出(`compute_oto` / `_vcv` / `_vc` / `_steady`、`detect_moraic_nasal`) |
| `kana.rs` | かな → モーラ(休符・小書き母音・ヴ・ん・ー)、ローマ字ファイル名、Shift_JIS |
| `batch.rs` | `OtoStyle`(Single / Vcv / Cvvc)、`context_of`(前の文脈)、`render_line`(1 行 → WAV + oto 値)、`render_preview`(見るための描画)、`dedupe_entries` / `assemble_voicebank` / `build_voicebank` |
| `lists.rs` | 内蔵リスト(くろ州式 8 モーラ構造、29 区画 × 5 行) |
| `zip.rs` | 無圧縮 ZIP の自前実装 |

`crates/core/examples/`: `build_bank`(リスト → ZIP をネイティブで)、`bench`(形状計算と音響の時間の内訳)。`crates/core/tests/data/`: VTL のネイティブ出力(基準データ)。`tools/vtl_reference/`: その基準データを作る C++。

### 3.2 `crates/wasm/src/lib.rs`(wasm-bindgen の薄い層。配列で返し、JSON は TS)

| API | 役割 |
|---|---|
| LF 関連、`geometry_info` | 声質・骨格のプレビュー |
| `Engine(speaker_xml)` | 1 ワーカーの合成器(話者 + 子音)。`render_line`、`preview`、`apply_consonant_state` |
| `BatchConfig(style)` | 形式・f0・圧力・長さ・サンプリング周波数・形状ストライド・ノイズ種・`set_speaker_geometry` |
| `plan_list` → `ListPlan`、`builtin_list`、`suggest_list_style` | リストの解析(行ごとのエラー)、内蔵リスト、リストの内容から形式(single / vcv / cvvc)を推定(#38) |
| `RenderedLine`、`new_assembler` → `Assembler` | ワーカーの結果を集めて重複排除・ZIP 化(`add_wav` / `add_entry` / `finish` / `zip` / `oto_text` / `errors`)。**ストリーミング版(#48)**: `add_wav_meta`(名前・サイズ・CRC32 だけ登録)→ `finish_stream` → `StreamArchive`(ローカルヘッダとトレーラ。WAV 本体は JS 側の Blob のまま連結する) |
| `Preview` | 音声・トレース・矢状断面フレーム・モーラの時刻(スクラブ用) |
| `ConsonantModel` | 子音エディタ用のモデル(基準形状の取得・設定、補間、上書き、`view`、`state_text` / `apply_state_text`) |
| `ShapeView`、`closure_area_cm2`、`reference_geometry` | 形状の表示用データ、閉鎖の閾値、話者の基準ジオメトリ |

### 3.3 `web/src/`(TypeScript + Vite。UI は Canvas 2D)

| ファイル | 役割 |
|---|---|
| `main.ts` `controls.ts` `plots.ts` `style.css` `capabilities.ts` | 画面の枠(サイドバー・ドロワー)、スライダー・セグメント等の部品、LF・声道の描画、スタイル、実行モードの判定 |
| `voice-view.ts` `voice-store.ts` | ① 声質エディタ。作る声(`VoiceDesign`)の保存と、ワーカーへの受け渡し(`voiceForSynth`)。LF 波形は参考プレビューで合成には効かない |
| `geometry-view.ts` `geometry.ts` `geometry-store.ts` `speaker-store.ts` | ② 骨格エディタ。値の保存、基準ジオメトリ、「声への反映」の説明。**`speaker-store.ts` が話者ファイル(.speaker)の読み込み・保存・変更通知を持つ**(#35)。話者が変わると `consonant-store` がモデルを作り直すので、**子音ビューは `onSpeakerChange` で取り直す必要がある**(解放済みの Wasm オブジェクトを使わない) |
| `consonant-view.ts` `consonant-store.ts` `shape-plots.ts` | ③ 子音エディタ。モデルは `consonant-store`(localStorage に保存、ワーカーへ状態を渡す) |
| `scrub-view.ts` `scrub-plots.ts` `preview-worker.ts` `preview-types.ts` | ④ スクラブ。描画はワーカーで |
| `export-view.ts` `batch-runner.ts` `batch-worker.ts` `batch-types.ts` | ⑤ 書き出し。ワーカープール(動的割り当て、中止、進捗) |

`web/tests/smoke.mjs`: CI の実ブラウザ・スモークテスト。`web/src/wasm-pkg/` は wasm-pack の出力(git 管理外。無いと `tsc` が通らない)。

## 4. データの流れ(つながりが分かりにくい 3 つ)

1. **音声の生成**: リスト 1 行 → `kana::split_morae` → `batch::build_items`(ん は次のモーラで n/m/ng/N に決まる)→ `mora::build_sequence`(ジェスチャスコアと各モーラの時刻 `Slot`)→ `render::render_score`(曲線 → 形状 → 管 → TDS)→ 音 + トレース → `oto::detect_events` → `compute_oto*`(形式ごと)→ WAV + oto の値。子音の形は `ConsonantEditor` から(**手動上書きが効く**)。管は `VocalTract::get_tube`(**骨格の拡縮と軟口蓋の開き**を含む)。
2. **編集状態の伝播**: 子音エディタの編集 = メインスレッドの `ConsonantModel`。`state_text()`(差分だけのテキスト)を、ワーカーの初期化メッセージ(書き出し)とリクエスト(スクラブ)で渡し、ワーカーの `Engine::apply_consonant_state` が反映する。骨格の値は `speakerGeometryForSynth()`(基準と同じなら null)を同じ経路で渡し、`BatchConfig::set_speaker_geometry`。**ワーカーは編集状態を自分では覚えない**(毎回渡される)。
3. **音源の組み立て**: ワーカーが `RenderedLine`(WAV と oto 値)を返す → メインスレッドの `Assembler` に **リスト順に** 追加 → `finish`(同じ alias は最初の 1 件、使われない WAV は除外、oto.ini は Shift_JIS、ZIP は無圧縮)。

## 5. 次にやること(優先順)

**A. 聴いての確認と調整(最優先。耳が必要で、私にはできない)** — 一覧は Issue #28(Gemini 作成のチェックリスト)。
- 済み: #37 副鼻腔・梨状窩(オーナー評価: 改善している)。
- 未確認: 語尾の ASCII 子音・`R`(#49)、CVVC の `- CV` と ん の CV(#44)、f0 の高い声(400 Hz 以上。#46)、**子ども・女性のプリセット(PR #50。これを聴いてからマージする)**。
- 生成した WAV を UTAU / OpenUtau で鳴らす。母音の鳴り(話者データはドイツ語話者なので、日本語の「う」「え」「お」に違和感が出るかも)、鼻音、摩擦音、破裂音の VOT、波形の先頭のクリック。
- **oto の数値の妥当性。** Gemini が #29 に書いた、つくよみちゃん UTAU 音源(`tyc-utau.zip`)との照合結果(Gemini の報告であり、**私は実物を取得できていないので未検証**): 通常の VCV 989/996 件が「offset 基準の負値」、固定部が一律 125 ms、VCV の overlap が `preutterance/3`、語頭は `overlap=0`。今のこのツール(`oto.rs`)は、CV/VCV は overlap = 先行発声/3(5〜40 ms に制限。**これはつくよみ音源の式と同じ**)、固定部(consonant)= 先行発声 + 30 ms、語頭 `- あ` も overlap = 先行発声/3。**差があるのは固定部(一律 125 ms か 先行発声 + 30 ms か)と、語頭の overlap(0 か 先行発声/3 か)**。聴感に直結するので、実物と並べて決める。オーナーは「つくよみちゃんの UTAU 音源を引っ張ってこれるなら、UTAU 側の見本にしてよい」と言っている。**私のサンドボックスからは公式サイト(tyc.rei-yumesaki.net)に届かない**(許可ドメイン外)。オーナーが zip をアップロードすれば、`tools/oto_check.py` と同じ見方で直接比べられる。
- モーラのタイミング(`mora.rs` の `consonant_timing`)は /ka/ で調整しただけ。各子音の閉鎖長・摩擦の長さ・VOT は未検証。
- オーナーの Android 実機(Via)で、書き出し・スクラブ・子音エディタ・骨格・**ドロワーの右スワイプ**・**フルリスト(145 行)の書き出しでのメモリ**が動くか。モバイル幅の見た目も実機で。

**B. モデルの細部**
- 皮膚放射・経軟口蓋結合(VTL の既定で有効)は未実装。
- 声門を骨格エディタに連動させる: PR #50(聴感待ち)。断面積は 1 乗のまま(§8)。断面図(スクラブ・子音エディタ)は拡縮されず、話者ファイルの解剖のまま。
- 鼻腔のスケールは容積だけ。軟口蓋の開き(`VO`)は骨格と独立。

**C. 記法・形式**
- **促音「っ」(Issue #25)**: Gemini のリベース版は #44 と `batch.rs` で衝突するため、**手で統合が要る**。音が変わる記法なので聴感の確認も要る。
- ラ行の前の ん(いまは n)、鼻音化した母音そのもの。
- UTAU の周波数表 `*_wav.frq` を ZIP に同梱(#51/#58)。形式は UTAU 本体・resampler の解析で確定した定義に合わせた: フレーム数 = サンプル数/256+1、振幅は 512 点 Hann 窓 RMS の 16bit 尺度、予約 16 バイトはゼロ、無声フレームは 0(合成時に平均へ置換される)。**UTAU 実機での聴感は未確認**。

**D. 品質・運用**
- ストリーミング ZIP(#48)はバイト一致だけ確認した。**メモリ削減そのものは未計測**。
- 速度: 8 モーラ(約 4 秒)の行が、Firefox のワーカー 1 本で約 5 秒、ネイティブで約 1.6 秒(`docs/DEV_ENVIRONMENT.md` §6)。形状計算が約 7 割。#33 で交差判定と TDS 係数の更新は高速化済み(出力はビット一致)。
- 画面: ドロワーの背景が透けて、**開いたとき右上の `✕` が下の `≡` と重なって見える**(元からの透けに #45 の `✕` が加わった。デザインの判断待ち)。
- `CLOSURE_AREA_CM2`(閉鎖の閾値 0.05 cm²)、`REUSE_TOLERANCE`(1e-6)、`geometry_stride`(既定 2)は経験的な値。
- 65 Hz では「ぶだがんぱん」のピークが 0.90 まで上がる(クリップはしない)。低い f0 の音源ではレベルを見る。

## 6. 検証のしかた

- Rust: `cargo test -p vt2umora-core`(`[profile.test] opt-level = 2`。`cargo test` のフィルタは 1 つだけ)。ネイティブで音源を作る: `cargo run --release -p vt2umora-core --example build_bank -- <single|vcv|cvvc> <list.txt|builtin> <out.zip> [最大行数]`。速度の内訳: `--example bench`。
- Wasm と web: `cd web && npm ci && npm run build`(wasm-pack → tsc → vite)。**実ブラウザでの確認手順は `docs/DEV_ENVIRONMENT.md`**(このサンドボックスでも、conda-forge から Firefox を入れて Selenium で操作できる。検証用スクリプトは `tools/browser/`)。
- VTL との一致: `tools/vtl_reference/` を g++ でビルドして基準データを再生成できる(`docs/DEV_ENVIRONMENT.md` §5)。基準データは `crates/core/tests/data/` にコミット済み。
- **出力のバイト比較**(「音は変わらない」の確認): 直前の main と変更後で `build_bank` を同じ引数で回し、`cmp` する。リストは内蔵 10 行(`vcv builtin ... 10`)に加えて、鼻音・摩擦音・破擦音・拗音・ん・休符を含む短いリスト(なまんさ / しゃちつふ / `_ぱたかぎゅ_ぴょ` / ぶだがんぱん)を `cvvc` で。**比較元は同じコミット系列の main で作り直す**。f0 や話者ジオメトリを変えたいときは、`build_bank` をコピーした一時の example で `BatchOptions.mora.f0_hz` / `speaker_geometry` を設定する(コミットしない)。
- **実ブラウザの ZIP のバイト比較**: main と変更後をそれぞれ `npm run build` し、`dist` を別の場所に退避して別ポートで配信(`python3 tools/browser/serve.py <dir> <port>`)、環境変数 `BASE=http://localhost:<port>` を付けて `tools/browser/check_export.py` を実行し、ダウンロードした ZIP を `cmp` / `zipfile` で比べる。
- **oto.ini の見方**: `python3 tools/oto_check.py A.zip [B.zip]`。右ブランクの位置、tsuru の `NO_STRETCH_RANGE` 規則の違反数、右ブランクが次のモーラの音に届く件数、伸縮範囲を出す。
- ブラウザ検査(`tools/browser/`): `check_speaker.py`(話者ファイル → 子音編集 → スクラブ → 再読み込み)、`check_drawer.py`(390 px 幅のドロワー。フォーカス・Escape・✕・スクリム・デスクトップ幅)。新しい検査を書いたら、**パッチなしの main で失敗することを確認**してから信用する。
- **参照実装 tsuru**(`delta-kimigatame/tsuru`、UTAU のレンダラー。clone 可能): `src/utils/voiceBankDiagnostics.ts`(oto の診断。右ブランクの規則)、`src/lib/Phonemizer/JPAutoPhonemizer.ts`(CVVC の子音表: 例 てぃ→ty、でぃ→dy、すぃ→s、ひ→hy、ち→ch)。`Presamp.ts` は音源の `presamp.ini` を読む(このツールの音源は同梱しない)。oto の規則を決めるときの一次情報として使う。

## 7. VTL との意図的な差分・未実装

- 皮膚放射・経軟口蓋結合は未実装。副鼻腔・梨状窩は #37 で実装(VTL の実測との一致は Gemini の主張で、**こちらでは再現できていない**)。
- VTL では弱い雑音源が起動しない癖(現在振幅を 0 に戻す処理)がある。息漏れ声のために直した(`tds.rs` のコメントと `VTL_NOTES.md` §6)。
- パラメータ曲線はスコアの終わり + 10 ms まで(VTL は残りを中立値で埋める)。
- 子音形状は `ConsonantEditor` から取るので手動上書きが効く。「ふ」用の `ll-labial-fricative` は VTL の形状ではなく、両唇閉鎖の LD に +0.14 cm したもの。
- 交点の探索は、VTL の既定(タイル分割)ではなく全三角形(+ 同じ側の打ち切り)。結果は同じ。
- **VTL と同様に、唇ダイポール雑音は鼻孔の放射行にも入る**(VTL の癖をそのまま移植)。
- 管の拡縮(骨格)は VTL にない独自の機能。§8 の設計判断を参照。

## 8. 設計判断の記録(なぜそうしたか)

- **ん/ン の振り分け**: 後続モーラの子音で決める(m・p・b → m、k・g → ŋ、n・t・d・ch・ts・j・z・r → n、母音・s・sh・h・f・y・w・語末 → N)。UTAU 界隈の慣習(n・m・ŋ は同じ「ん」、N だけが別物で「ン」)に合わせ、alias は閉鎖型が「ん」、N が「ン」。出典と詳細は `docs/UTAU_NOTES.md`。
- **最小フィルイン順のコレスキー**: 鼻腔の分岐で、単純な最小次数法は非単体頂点を選んでフィルインが 41 個出た。最小フィルイン(同点は次数→番号)なら 0(テスト `elimination_order_adds_no_fill_in`)。
- **形状計算の削減**(速度): 変化が 1e-6 未満なら管を再利用 + `geometry_stride`(ストライド 2 で oto は最大 2 ms、4 で 6 ms しかずれない。テスト `a_coarser_geometry_step_keeps_the_oto_and_the_level`)。既定は書き出しが 2、スクラブは 1(絵の正確さ優先)。
- **骨格の拡縮は断面積を 1 乗**: 完全な相似(2 乗)だと、拡縮されない声門に対して短い声道が細くなりすぎ、声門の Helmholtz 共鳴による余分な低い共鳴(約 205 Hz)が出てフォルマントが壊れる(実測)。1 乗なら 16.9 → 14.8 / 11.5 cm で共鳴の移動が 1/L に 2 % 以内で一致(テスト `a_shorter_vocal_tract_raises_the_resonances`)。声門も拡縮するなら 2 乗にできる。
- **右ブランクは UTAU の規則**(#41): `cutoff >= 0` は WAV の終わりから、`cutoff < 0` は **offset からの長さ**(絶対位置 = offset + |cutoff|)。以前は「WAV の終わりまでの残り」に符号だけ付けて出しており、複数モーラの WAV で右ブランクが次以降のモーラの音まで届いていた(CVVC の試験リストで 23/27 件。修正後は 2/27)。**音は変わらず oto の値だけが変わる**ので、以前に作った音源は作り直す。
- **CVVC の子音の対応は tsuru の表に合わせる**(#44): イ段の VC は `ky ny my ry gy by py hy`(て ぃ→ty、でぃ→dy)、`すぃ` は s のまま、ち→ch、し→sh。
- **ストリーミング ZIP**(#48): WAV は Blob のまま持ち、Wasm には名前・サイズ・CRC32 だけを渡して、ローカルヘッダとトレーラを組み立てる(`stream_plan_*`)。出力は従来の ZIP とバイト一致(テストと実ブラウザで確認)。
- **ワーカーは状態を持たない**: 編集状態と骨格は毎回メッセージで渡す(同期の不整合を避ける)。
- **同じ alias は最初の 1 件**: UTAU が最初の一致を使うため。使われない WAV は ZIP から外す。
- **WAV 名は `NNN_ローマ字.wav`**(NNN = 読めた行の通し番号 + 1、ん は `N`)。ASCII だけなので文字コードの問題がない。`oto.ini` は Shift_JIS(CP932)、ヴ は `ゔ` から 0x8394 に変換。
- **ZIP は無圧縮**: 実装が小さく、WAV は圧縮してもほとんど縮まない。
- **モジュールの先頭で Wasm を呼ばない**: `init()` の前に呼ぶとアプリ全体が起動しない(過去に実際に起きた。`voice-view.ts`)。ビュー作成関数の中で初期化する。CI のスモークテストが再発を防ぐ。

## 9. はまりやすい点

- 出力を `| head -N` で切ると、Rust の `println!` が panic して(`panic = "abort"`)「Aborted」になる。バグではない。
- `VocalTract` / `Tube` は巨大でスタックに載らない(`new` / `Box` でヒープに確保)。
- ローカルの apt の rustc は 1.75 で、新しい wasm-bindgen はビルドできない。wasm クレートの検証は conda-forge の Rust(1.100)で(`docs/DEV_ENVIRONMENT.md`)。`Cargo.lock` はコミットしていない。
- `web/` の `tsc` は `web/src/wasm-pkg/` が無いと通らない(`npm run wasm` を先に)。
- ファイル入力欄は複数の画面にある(骨格・子音の両方が `.json`)。テストでは画面で絞って選ぶ(`#view-consonant input[type=file]`)。
- サンドボックスの `/tmp` の静的サーバーなどは、会話が途切れると止まる。検証前に毎回起動し直す。
- WAV を `postMessage` で渡すときは `Transferable` にする(コピーは数十 MB になる)。
- **GitHub Actions の `Build (wasm-pack + tsc + vite)` の段が、コードと無関係に一過性で失敗することがある**(#38 の初回、#50 の初回。どちらも `rerun-failed-jobs` で成功)。Rust のテストが通っていて手元でビルドが通るなら、まず `POST /actions/runs/{id}/rerun-failed-jobs`。
- CI のログ本文は `results-receiver` など許可外のドメインにあり取れない。取れるのは `actions/runs/{id}/jobs`(ステップ名と成否)と `check-runs/{job_id}/annotations`。
- **連続してマージすると、先の main の CI が `cancelled` になる**(concurrency による取り消し)。直後の run が緑になればよい。
- **マージできない(衝突のある)PR には CI が走らない**(`actions/runs?branch=...` が空になる)。`GET /pulls/{n}` の `mergeable` が `None/unknown` のときは 10〜15 秒待って取り直す。衝突していたら、ローカルで `git rebase main` → 解決 → `git push --force-with-lease`。
- シェル: このサンドボックスのツールは `/bin/sh`(dash)で動く。`${var:0:50}` のような bash 記法は `Bad substitution` になる。複数行のスクリプトは `#!/bin/bash` のファイルにして `bash` で実行する。**`pkill` と、バックグラウンドの起動を同じコマンドに混ぜない**(ツールごと落ちる)。サーバーは `subprocess.Popen(..., start_new_session=True)` で別のコマンドとして起動する。
- `cut -c` や `head -c` は日本語をバイトで切って出力が壊れる。日本語を含む出力は Python で切る。
- `tools/browser/__pycache__` はコミットしていた(`.gitignore` で除外した。検証のたびに差分が出ていた)。

## 10. オーナーとの約束・メモ

- オーナーから: **tsuru(`https://github.com/delta-kimigatame/tsuru`)を参考にしてよい**(oto の規則・診断の一次情報として使っている)。つくよみちゃんの UTAU 音源は、取得できるなら UTAU 側の見本にしてよい(取得できていない。§5-A)。
- 参照元: VocalTractLab(GPL-3.0、流用可)、CHIMERA(`jamesondh/chimera-vocal-synth`、MIT、流用可。声門は LF ではなく面積波形方式なので LF では使っていない)。出典は `THIRD_PARTY_NOTICES.md`。
- `resources/JD3.speaker`(VTL リポジトリ同梱のデータ)は GPL-3.0 として扱って同梱している。作者側から別の条件が示されたら同梱をやめる。
- UTAU 界隈の調査で参照した記事は `docs/UTAU_NOTES.md` に出典付きで記録した(要約のみ。本文の引用はしていない)。くろ州氏のリスト本体(txt)は note が自動取得を禁止しているため取得していない。**記事の説明から構造を再現した**もので、リストの正確な内容と一致する保証はない(オーナーが実物を持っていれば、`# 区画名` 付きのテキストとして読み込める)。
