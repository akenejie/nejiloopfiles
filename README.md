# nejiloopfiles (English)

**One source tree into n output trees — folder names and file names included.**

`nejiloopfiles` expands a source tree into an output tree. Put the marker
`nejiloopfiles(lang)` in a folder name, a file name, or a line of a file,
and that part is made once per item of `lang`:

```text
src/nejiloopfiles(lang)/index.html     ← lang = ["ja", "en"]
  ↓ nejiloopfiles --input src --output out
out/ja/index.html
out/en/index.html
```

Because the tool never reads the files it expands, the very same marker
works in HTML, Markdown, Pug or LaTeX. The data it repeats is the
data that appears in the tree itself.

It is a plain expander. It has no opinion about what it expands, what
compiles the result, or where the result goes.

## Concept

- **The data lives in the tree.** A variable is defined in `nejiloopfiles.json`
  at the root of the source tree, and the items are written next to the code
  that uses them.
- **The marker is the loop.** `nejiloopfiles(lang)` in a folder name means
  "once per item of `lang`". `nejiloopfiles(lang)` in a file name means the
  same for files. `nejiloopfiles(lang)` inside a file means "insert the
  current value here".
- **Nothing else changes.** The tool never rewrites a file, never reformats
  an object, never guesses. Only the markers are touched. The bytes around
  them are the bytes you wrote.
- **The tool is language-agnostic.** It does not parse the files it expands.
  What a marker means in your language is up to your language.

## Usage

```sh
nejiloopfiles --input src --output build
```

```text
USAGE:
    nejiloopfiles --input <dir> --output <dir>

OPTIONS:
    -i, --input <dir>    source tree (contains nejiloopfiles.json)
    -o, --output <dir>   destination tree
    -h, --help           print this help
    -V, --version        print version
```

The source tree is copied into the destination tree. Folders, file names and
file contents that carry a `nejiloopfiles(X)` marker are expanded once per
item of the variable; everything else is copied as it is. Files that are not
UTF-8 are copied as they are. The destination tree is created if it does not
exist, and it is not cleaned: an existing file is overwritten, an existing
folder is merged into, a file left over from an older run stays as it is.

An unknown variable, a broken configuration file or a missing lookup is an
error. Errors are written to stderr and the exit status is 1.

## Configuration

`<input>/nejiloopfiles.json` defines the variables. The file itself is never
copied into the destination tree.

```json
{
	"lang": ["ja", "en"],
	"lang2": "nejiloopfiles(...lang)",
	"tagslug": {"lookup": "nejiloopfiles(lang)/article"}
}
```

| Form | Meaning |
|---|---|
| `"X": ["a","b"]` | fixed items (the loop runs twice). An element that is a spread marker (`"nejiloopfiles(...Y)"`) is replaced by the items of `Y` |
| `"X": "nejiloopfiles(...Y)"` | the items of `Y` (an alias) |
| `"X": "some text"` | one item, the text itself — even when a variable of that name exists |
| `"X": {"lookup": [...]}` | items collected from the `nejiloopfiles{"x":1}` assignments in the given path (a file or a directory). See [What a lookup collects](#what-a-lookup-collects) |

The configuration file is never expanded: its values are read as they are.
Only the tree is expanded.

- a value that is exactly a spread marker refers to that variable, so
  `"lang2": "nejiloopfiles(...lang)"` is an alias for `lang`
- an array may mix literals and spread markers:
  `"hoge": ["nejiloopfiles(...lang)", "nejiloopfiles(...tagslug)"]` holds
  `"ja"`, `"en"`, `"self-intro"`, `"dev-diary"`
- the spread marker is the only marker that works in the configuration
  file. `"lang2": "nejiloopfiles(lang)"` and
  `"hoge": ["nejiloopfiles(lang)"]` are errors, because outside the
  configuration file `nejiloopfiles(lang)` means one value, not the list
- a plain name is never a reference: `"lang2": "lang"` is one item, the text
  `"lang"`
- a `lookup` path is relative to the root of the source tree and is used
  **as it is** — the path before the expansion. A marker in it is just part of
  the folder or file name, so `nejiloopfiles(lang)/article` points at the
  folder that carries the marker in the source tree. `"*"` walks every file
  of the source tree.

An alias is how a second loop variable is added. With

```json
{
	"lang": ["ja", "en"],
	"lang2": "nejiloopfiles(...lang)"
}
```

a path `nejiloopfiles(lang)/nejiloopfiles(lang2)` produces the four
combinations — `ja/ja`, `ja/en`, `en/ja`, `en/en` — while the same variable
used twice in one path repeats the same value.

### What a lookup collects

A lookup path is a file or a directory, relative to the root of the source
tree — the directory that holds `nejiloopfiles.json` — and is used as it
is, before the expansion.

If the path is a directory, every file in it is read. In each
file every `nejiloopfiles{...}` assignment is read, and the ones whose key
is the name of the variable give their value:

```text
src/lookup/
	a.txt     ← nejiloopfiles{ "x": "one" }, nejiloopfiles{ "x": "two" }
	b.txt     ← nejiloopfiles{ "x": "three" }, nejiloopfiles{ "y": "…" }
```

With `"x": {"lookup": "lookup"}` the items of `x` are `one`, `two` and
`three`. The assignment of `y` belongs to another variable and is left
alone. A subdirectory of the path is not searched. A file that is not UTF-8
is ignored.

### The assignments that are collected (JSON rules)

The collected assignments are read as JSON (`"key": value`):

- strings are always in double quotes — that is what RFC 8259 says, and
  single quotes are not valid JSON, so they are not read
- keys must be quoted (`{"tagslug": "a"}`, not `{tagslug: "a"}`)
- a value may be a string, an array, or an object
- `{`, `}`, `,`, `]` and `//` inside a string are just characters
- comments (`// …` and `/* … */`, the same notation as JSONC) are ignored:
  a commented-out assignment contributes no item, and the braces inside it do
  not affect any other line

## Marker syntax

| Notation | Expansion |
|---|---|
| `nejiloopfiles()` | the item of the innermost loop (`nejiloopfiles(lang)nejiloopfiles()test.txt` → `jatest.txt`) |
| `nejiloopfiles(X)` | the current value of `X` (`nejiloopfiles(lang)` → `ja`) |
| `nejiloopfiles(...X)` | every item of `X` as a `"a","b"` list (the outer quotes are dropped, so it dissolves into the string around it: `"nejiloopfiles(...lang)"` → `"ja","en"`) |
| `nejiloopfiles{"x":1}` | the prefix only is removed; the body is left exactly as it is |
| `nejiloopfilesa` | `nejiloopfiles` (the escape; the trailing `a` is consumed as the marker. Use it for the word `nejiloopfiles` itself) |

### Object assignments

The `nejiloopfiles{"x":1}` prefix never interprets the body. Only the prefix is removed,
so the result is still valid code of whatever language you wrote it in.

```js
const user = nejiloopfiles{
  "name": "Taro",
  "age": 28,
  "skills": ["Pug", "HTML", "CSS"]
};
```

expands to

```js
const user = {
  "name": "Taro",
  "age": 28,
  "skills": ["Pug", "HTML", "CSS"]
};
```

`user.name` and `user.skills` keep working, because nothing but the prefix
was touched.

### Example

The source tree:

```text
src/
	nejiloopfiles.json                       ← the variables
	nejiloopfiles(lang)/
		index.html
		article/
			self-intro.html                    ← nejiloopfiles{ "tagslug": "self-intro" }
			dev-diary.html                     ← nejiloopfiles{ "tagslug": "dev-diary" }
		tags/
			nejiloopfiles(tagslug).html        ← one file per item of tagslug
```

`src/nejiloopfiles.json`:

```json
{
	"lang": ["ja", "en"],
	"tagslug": {"lookup": "nejiloopfiles(lang)/article"}
}
```

`src/nejiloopfiles(lang)/article/self-intro.html` — the assignment is what the
lookup collects:

```html
<article>
	<h1>自己紹介</h1>
	<!-- nejiloopfiles{ "tagslug": "self-intro" } -->
</article>
```

`src/nejiloopfiles(lang)/tags/nejiloopfiles(tagslug).html` — the file that is
repeated once per item:

```html
<h1>tag: nejiloopfiles(tagslug)</h1>
```

```sh
nejiloopfiles --input src --output out
```

The destination tree becomes:

```text
out/
	ja/
		index.html
		article/
			self-intro.html
			dev-diary.html
		tags/
			self-intro.html
			dev-diary.html
	en/
		index.html
		article/
			self-intro.html
			dev-diary.html
		tags/
			self-intro.html
			dev-diary.html
```

- the lookup walked `nejiloopfiles(lang)/article` in the source tree and
  collected two items of `tagslug` from the assignments inside those files,
  so the loop ran twice
- the `lang` loop made `ja/` and `en/`, and every file below it was copied
  into both
- the marker in the file name was replaced by the item, and the marker in the
  contents by the current value
- the articles were copied into both languages, and `nejiloopfiles.json` was
  not copied at all
- the same variable twice in one path repeats the same value (it is not a
  cross product; use an alias such as `nejiloopfiles(lang)nejiloopfiles(lang2)`
  when you need one)
- every folder and file is expanded, including hidden ones and those whose
  name starts with `_`. Only the markers change anything.

### With Pug

The tool does not care what language a file is written in. It only replaces
the marker, so the file stays valid code of that language:

```text
src/
	_common.pug                          ← the mixins, written by hand
	nejiloopfiles(lang)/
		index.html.pug
```

`src/_common.pug` — `+ja` prints its block when the language is Japanese,
`+en` when it is English:

```pug
mixin ja
	if lang === 'ja'
		block

mixin en
	if lang === 'en'
		block
```

`src/nejiloopfiles(lang)/index.html.pug`:

```pug
- var lang = "nejiloopfiles(lang)"
include /_common.pug
doctype html
html(lang=lang)
	head
		title
			+ja アケネＪ公式サイト
			+en Akenejie Official Site
```

After the expansion the marker is the current item, and the file is still a
Pug file:

```pug
- var lang = "ja"
include /_common.pug
doctype html
html(lang=lang)
	head
		title
			+ja アケネＪ公式サイト
			+en Akenejie Official Site
```

Compile it with Pug as usual and the result is an ordinary HTML page, one
per language:

```html
<!DOCTYPE html><html lang="ja"><head><title>アケネＪ公式サイト</title></head></html>
```

```html
<!DOCTYPE html><html lang="en"><head><title>Akenejie Official Site</title></head></html>
```

`nejiloopfiles` interpreted no Pug at all. It only wrote `ja` where the
marker was. The title is Japanese in one page and English in the other,
because the mixin in `_common.pug` chose it.

## Build

Rust only, no dependencies.

```sh
cargo build --release
cargo test
```

The binary is written to `target/release/nejiloopfiles`.

## License

This repository is licensed under the **Material Equivalence Public
License, version 0.3 (MEPLv0.3)** — 物理的等価交換パブリックライセンス
バージョン 0.3. The full text is in `LICENSE.md`.

Copyright © 2026 アケネＪ / Akenejie

This software is provided “as is”, without warranty of any kind.

---

# nejiloopfiles (日本語)

**1つのソースツリーを n 個のツリーに。フォルダ名もファイル名も。**

`nejiloopfiles` は展開元ツリーを出力ツリーへ展開します。フォルダ名でも
ファイル名でも 1 行でも、`nejiloopfiles(lang)` とマーカーを書くと、そこが
`lang` のアイテム数だけ作られます。

```text
src/nejiloopfiles(lang)/index.html     ← lang = ["ja", "en"]
  ↓ nejiloopfiles --input src --output out
out/ja/index.html
out/en/index.html
```

ツールは展開先のファイルを読みません。だからまったく同じマーカーが HTML
でも Markdown でも Pug でも LaTeX でも使えます。繰り返すデータは、ツリー
の中に現れたデータそのものです。

これはただの展開ツールです。何を展開するか、その結果を誰がコンパイルするか、
出力先をどこにするかには一切口出ししません。

## コンセプト

- **データはツリーの中に置く**: 変数は展開元ツリーのルートにある
  `nejiloopfiles.json` で定義し、アイテムはそれを使う場所のそばに書きます
- **マーカーがループそのもの**: フォルダ名中の `nejiloopfiles(lang)` は
  「`lang` のアイテムぶん繰り返す」、ファイル名中の同じ文字列も同様、
  ファイル中の `nejiloopfiles(lang)` は「ここに現在値を入れる」になります
- **それ以外は何も変えない**: ファイルを書き換えたり、オブジェクトを整形し
  たり、推測したりはしません。変わるのはマーカーだけで、その前後のバイト列
  はあなたが書いたままです- **言語に依存しない**: 展開先のファイルを解析しません。マーカーがその言語で
  何を意味するかは、その言語側に帰属します

## 使い方

```sh
nejiloopfiles --input src --output build
```

```text
USAGE:
    nejiloopfiles --input <dir> --output <dir>

OPTIONS:
    -i, --input <dir>    source tree (contains nejiloopfiles.json)
    -o, --output <dir>   destination tree
    -h, --help           print this help
    -V, --version        print version
```

展開元ツリーを出力ツリーへ写します。`nejiloopfiles(X)` マーカーを持つ
フォルダ・ファイル名・ファイル内容は変数のアイテムぶんだけ展開され、
それ以外はそのままコピーされます。UTF-8 でないファイルはそのままコピー
されます。出力ツリーは、なければ作られ、空にはされません。既存のファイル
は上書きされ、既存のフォルダには中身がマージされ、前回の実行から残った
ファイルそのまま残ります。未知の変数・壊れた設定ファイル・見つからない
lookup はエラーです。エラーは stderr に出力され、終了ステータスは 1 です。

## 設定

`<input>/nejiloopfiles.json` で変数を定義します。この設定ファイル自身は
出力ツリーへコピーされません。

```json
{
	"lang": ["ja", "en"],
	"lang2": "nejiloopfiles(...lang)",
	"tagslug": {"lookup": "nejiloopfiles(lang)/article"}
}
```

| 形式 | 意味 |
|---|---|
| `"X": ["a","b"]` | 固定アイテム（ループは2回）。要素が Spread マーカー（`"nejiloopfiles(...Y)"`）なら `Y` のアイテムにSpreadする |
| `"X": "nejiloopfiles(...Y)"` | `Y` のアイテム（エイリアス） |
| `"X": "ただの文字列"` | その文字列 1 つだけ（同じ名前の変数があっても参照ではない） |
| `"X": {"lookup": [...]}` | 指定パス（ファイルでもディレクトリでもよい）にある `nejiloopfiles{"x":1}` 代入からアイテムを集める。[lookup が集めるもの](#lookup-が集めるもの)を参照 |

設定ファイルは展開の対象にしません。値はそのまま読まれ、展開されるのは
ツリーだけです。

- 中身が Spread マーカーの値は変数を参照します。
  `"lang2": "nejiloopfiles(...lang)"` は `lang` のエイリアスです
- 配列はリテラルと Spread マーカーを混ぜられます。
  `"hoge": ["nejiloopfiles(...lang)", "nejiloopfiles(...tagslug)"]` は
  `"ja"`, `"en"`, `"self-intro"`, `"dev-diary"` の 4 つです
- 設定ファイルで使えるのは Spread マーカーだけです。
  `"lang2": "nejiloopfiles(lang)"` と
  `"hoge": ["nejiloopfiles(lang)"]` はエラーです。設定ファイルの外では
  `nejiloopfiles(lang)` はリストではなく値 1 つを表すからです
- ただの名前は参照になりません。`"lang2": "lang"` は `"lang"` という
  文字列 1 つです
- `lookup` のパスは展開元ツリーのルート起点で、**展開前のパスそのまま**を
  使います。パスの中のマーカーはフォルダ名・ファイル名の一部にすぎず、
  `nejiloopfiles(lang)/article` は展開元ツリーでマーカー付きのフォルダを指し
  ます。`"*"` で展開元ツリー内全ファイルを走査します。

エイリアスは 2 つ目のループ変数を足すのに使います。

```json
{
	"lang": ["ja", "en"],
	"lang2": "nejiloopfiles(...lang)"
}
```

このときパス `nejiloopfiles(lang)/nejiloopfiles(lang2)` は `ja/ja`,
`ja/en`, `en/ja`, `en/en` の 4 通りを作ります。同じ変数を 1 つのパスに
2 度使う場合は同じ値が 2 回入ります。

### lookup が集めるもの

lookup のパスは、ファイルでもディレクトリでもよく、展開元ツリーのルート
（`nejiloopfiles.json` のあるディレクトリ）起点で、展開前のパスそのままを
使います。

パスがディレクトリなら、その中のすべてのファイルを読みます。
ファイルの中の `nejiloopfiles{...}` 代入はすべて読まれ、キーが変数の名前
と同じものが値を加えます。

```text
src/lookup/
	a.txt     ← nejiloopfiles{ "x": "one" }, nejiloopfiles{ "x": "two" }
	b.txt     ← nejiloopfiles{ "x": "three" }, nejiloopfiles{ "y": "…" }
```

`"x": {"lookup": "lookup"}` のとき `x` のアイテムは `one`, `two`, `three`
です。`y` の代入は別の変数のものなので、そのままです。パスの中の
サブディレクトリは探しません。UTF-8 でないファイルは無視します。

### 収集する代入の書きかた（JSON の規則）

収集する代入は JSON（`"key": value`）として読まれます。

- 文字列は必ずダブルクォーテーション `"` で囲みます（RFC 8259 の JSON の
  仕様。シングルクォーテーション `'…'` は JSON では不正なので読まれません）
- キーの引用符は必須です（`{"tagslug": "a"}` と書きます）
- 値は文字列・配列・オブジェクトのいずれでもかまいません
- 文字列の中の `{` `}` `,` `]` `//` は、ただの文字です
- コメント（`// …` と `/* … */`。JSONC と同じ記法）は無視されます。
  コメントアウトした代入はアイテムを増やさず、その中の波括弧が他の行に
  影響することもありません

## マーカーの記法

| 記法 | 展開結果 |
|---|---|
| `nejiloopfiles()` | いちばん内側のループのアイテム（`nejiloopfiles(lang)nejiloopfiles()test.txt` → `jatest.txt`） |
| `nejiloopfiles(X)` | X の現在値（`nejiloopfiles(lang)` → `ja`） |
| `nejiloopfiles(...X)` | X の全アイテムの `"a","b"` 形式リスト（外側の引用符は外れるので、文字列の中に溶ける。`"nejiloopfiles(...lang)"` → `"ja","en"`） |
| `nejiloopfiles{"x":1}` | 接頭辞だけを除去します。中身はそのまま（文字列として解釈しません） |
| `nejiloopfilesa` | `nejiloopfiles`（エスケープ。末尾の `a` がマーカーの1文字ぶんを消費します。`nejiloopfiles` という語自体を書くときに使います） |

### オブジェクト代入

`nejiloopfiles{"x":1}` の接頭辞は中身のテキストを一切解釈しません。接頭辞だけが外れる
ので、展開後も「書いた言語として正しいコード」のままです。

```js
const user = nejiloopfiles{
  "name": "Taro",
  "age": 28,
  "skills": ["Pug", "HTML", "CSS"]
};
```

は

```js
const user = {
  "name": "Taro",
  "age": 28,
  "skills": ["Pug", "HTML", "CSS"]
};
```

になります。接頭辞以外には手を触れていないので `user.name` や
`user.skills` といった参照もそのまま動きます。

### 例

展開元のツリーは次のようになります。

```text
src/
	nejiloopfiles.json                       ← 変数定義
	nejiloopfiles(lang)/
		index.html
		article/
			self-intro.html                    ← nejiloopfiles{ "tagslug": "self-intro" }
			dev-diary.html                     ← nejiloopfiles{ "tagslug": "dev-diary" }
		tags/
			nejiloopfiles(tagslug).html        ← tagslug のアイテムごとのファイル
```

`src/nejiloopfiles.json`:

```json
{
	"lang": ["ja", "en"],
	"tagslug": {"lookup": "nejiloopfiles(lang)/article"}
}
```

`src/nejiloopfiles(lang)/article/self-intro.html` — lookup が拾うのはこの代入です。

```html
<article>
	<h1>自己紹介</h1>
	<!-- nejiloopfiles{ "tagslug": "self-intro" } -->
</article>
```

`src/nejiloopfiles(lang)/tags/nejiloopfiles(tagslug).html` — アイテムごとに
繰り返されるファイル。

```html
<h1>tag: nejiloopfiles(tagslug)</h1>
```

```sh
nejiloopfiles --input src --output out
```

展開後のツリーは次のようになります。

```text
out/
	ja/
		index.html
		article/
			self-intro.html
			dev-diary.html
		tags/
			self-intro.html
			dev-diary.html
	en/
		index.html
		article/
			self-intro.html
			dev-diary.html
		tags/
			self-intro.html
			dev-diary.html
```

- lookup が展開元ツリーの `nejiloopfiles(lang)/article` を走査し、それらの
  ファイルの中の代入から `tagslug` のアイテムを 2 つ集めたので、ループは
  2 回動きました
- `lang` のループが `ja/` と `en/` を作り、その下にあるファイルは両方に
  コピーされます
- ファイル名のマーカーはアイテムの値に、内容のマーカーは現在値に置き換え
  られます
- 記事は両方の言語にコピーされ、`nejiloopfiles.json` はコピーされません
- 同じ変数を 1 つのパスに 2 度使うと、同じ値が 2 回入ります（交差積では
  ありません。交差積が要るときは `nejiloopfiles(lang)nejiloopfiles(lang2)` の
  ように別変数を用意します）
- 隠しファイルや `_` で始まるものも含め、すべてのフォルダ・ファイルが展開
  されます。変わるのはマーカーだけです

### Pug との組み合わせ

ツールはファイルがどの言語で書かれているかを知りません。マーカーを置き換える
だけなので、その言語として正しいコードのまま残ります。

```text
src/
	_common.pug                          ← ミックスインは手で書く
	nejiloopfiles(lang)/
		index.html.pug
```

`src/_common.pug` — `+ja` は日本語のときだけ、`+en` は英語のときだけ
ブロックを出力します。

```pug
mixin ja
	if lang === 'ja'
		block

mixin en
	if lang === 'en'
		block
```

`src/nejiloopfiles(lang)/index.html.pug`:

```pug
- var lang = "nejiloopfiles(lang)"
include /_common.pug
doctype html
html(lang=lang)
	head
		title
			+ja アケネＪ公式サイト
			+en Akenejie Official Site
```

展開するとマーカーは現在値になり、ファイルは Pug のままです。

```pug
- var lang = "ja"
include /_common.pug
doctype html
html(lang=lang)
	head
		title
			+ja アケネＪ公式サイト
			+en Akenejie Official Site
```

あとはふつうに Pug でコンパイルすれば、言語ごとの HTML ページになります。

```html
<!DOCTYPE html><html lang="ja"><head><title>アケネＪ公式サイト</title></head></html>
```

```html
<!DOCTYPE html><html lang="en"><head><title>Akenejie Official Site</title></head></html>
```

`nejiloopfiles` は Pug を一切解釈していません。マーカーの位置にあった `ja`
という値だけを書いただけです。タイトルが日本語のページと英語のページが
あるのは、`_common.pug` のミックスインが選んだからです。

## ビルド

依存関係はありません。Rust だけで動きます。

```sh
cargo build --release
cargo test
```

バイナリは `target/release/nejiloopfiles` に出力されます。

---

## ライセンス

本リポジトリは **物理的等価交換パブリックライセンス バージョン 0.3
（MEPLv0.3）** の下でライセンスされています。全文は `LICENSE.md` に
収めています。

Copyright © 2026 アケネＪ / Akenejie

本ソフトウェアは「現状のまま（AS IS）」無保証で提供されます。
