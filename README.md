# VocalTract2UMora

調音物理モデリング(声門 + 声道 + 鼻腔の時間領域シミュレーション)で、**UTAU 音源(WAV + oto.ini)をブラウザだけで自動生成**するツール。Rust(WebAssembly)+ TypeScript。GitHub Pages で動く: https://arurion.github.io/VocalTract2UMora/

## できること

- **声質エディタ**: 作る声の設計(発声 pressed〜breathy・息漏れ・揺らぎ・かすれ・パルスの歪み、プリセット付き)。**スクラブ・プレビューと音源の書き出しに反映される。** LF 声門波(Rd・Ra・Rk/Rg)と微分声門流・スペクトル傾斜は参考プレビュー。
- **骨格エディタ**: 声道長・口腔の割合・鼻腔容積。JSON の入出力。**値は音声合成に反映される。**
- **子音エディタ**: 子音ごとに 3 つの基準形状(/aCa/ /iCi/ /uCu/)を、後ろの母音の位置(母音三角形)で補間。き・けなど口蓋化する音は、手動で上書きして保存できる。
- **スクラブ・プレビュー**: 矢状断面(舌と口蓋の接触を強調)、声道の最小断面積(閉鎖のタイミング)、声門の開きを、時間を動かしながら確認。
- **音源の書き出し**: くろ州式の長モーラリスト等を読み込み(内蔵リストもある)、**単独音 / 連続音(VCV)/ CVVC** の oto.ini を物理シミュレーションから自動生成して ZIP でダウンロード。ワーカーで並列生成。

## 開発

```sh
cargo test -p vt2umora-core                 # コアのテスト(113 件)
cd web && npm ci && npm run build           # wasm-pack → tsc → vite(wasm-pack が要る)
cd web && npm run dev                       # 開発サーバー
```
環境の作り方、実ブラウザでの検証、VTL の基準データの作り直しは `docs/DEV_ENVIRONMENT.md`。

## ドキュメント

| ファイル | 内容 |
|---|---|
| `docs/HANDOFF.md` | **引き継ぎ資料(最初に読む)**。現状、コードの地図、残作業、設計判断、複数エージェントでの進め方 |
| `docs/ARCHITECTURE.md` | 構成と設計の方針 |
| `docs/DEV_ENVIRONMENT.md` | 環境構築、実ブラウザでの検証、計測値 |
| `docs/UTAU_NOTES.md` | UTAU 界隈の慣習(ん/ン、VC/VCV、くろ州式リスト)と oto の規則 |
| `docs/VTL_NOTES.md` `docs/PORT_PROGRESS.md` | VocalTractLab の移植の記録 |
| `THIRD_PARTY_NOTICES.md` | 参照・流用したもの |

## ライセンス

GPL-3.0-or-later。VocalTractLab(GPL-3.0)の移植と、その話者データ `resources/JD3.speaker` を含む。詳細は `THIRD_PARTY_NOTICES.md`。
