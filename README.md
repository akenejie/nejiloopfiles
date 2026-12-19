# nejiloopfiles (English)

Have you ever needed to generate n files from a single source file? In programming languages, think of cross-compiling one codebase for amd64 and arm64, or for Linux, Windows, and macOS.

That works when your compiler or library supports cross-platform builds. But what if your language doesn't? What if you're writing a markup language like HTML or Markdown?

**Why not put iteration variables straight into your file names and folder names?**

`nejiloopfiles` expands a source tree into an output tree. Put the marker
`nejiloopfiles(lang)` in a folder name or a file name, and that folder or
file is made once per item of `lang`. Put it in a line of a file, and it
becomes the current item:

```text
src/nejiloopfiles(lang)/index.html     ← lang = ["ja", "en"]
  ↓ nejiloopfiles --input src --output out
out/ja/index.html
out/en/index.html
```

Because the tool never parses the files it expands, it performs no
conditionals and removes no unused code — it only passes variable values.
Switching the actual content is left to languages with mixins, macros, or
branches such as Pug, Readmix, or LaTeX, while the very same marker works
across all of them. The data it repeats is the data that appears in the
tree itself.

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

The source tree is expanded into the destination tree. A folder name or file name that carries a `nejiloopfiles(X)` marker is expanded once per item of the variable, and markers inside a file are replaced with the value; everything else is copied as it is. Files are read as bytes and only the marker is replaced, so the encoding does not matter.

The destination directory is created if it does not exist, and its contents
are never emptied. A file of the same name is overwritten, an existing folder
is merged into, and a file left over from an older run stays as it is.

An undefined variable, a malformed configuration file, or a `lookup` path
that does not exist is an error. Errors are written to stderr and the exit
status is 1.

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
| `"X": {"lookup": "path"}` | items collected from the `nejiloopfiles{"x":"a"}` assignments in the given path (a file or a directory). The value may be an array of paths. See [What a lookup collects](#what-a-lookup-collects) |
| `"exclude": ["png","jpg"]` | a reserved key: the files with these extensions are left alone. See [Files that are left alone](#files-that-are-left-alone) |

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
  **as it is** — the path before expansion. A marker in it is just part of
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
is, before expansion. The value may be an array of paths, and all of
them are read.

If the path is a directory, every file in it is scanned. In each
file every `nejiloopfiles{...}` assignment is collected, and the ones whose
key is the name of the variable give their value:

```text
src/lookup/
	a.txt     ← nejiloopfiles{ "x": "one" }, nejiloopfiles{ "x": "two" }
	b.txt     ← nejiloopfiles{ "x": ["three", "four"] }, nejiloopfiles{ "y": "…" }
```

With `"x": {"lookup": "lookup"}` the items of `x` are `one`, `two`, `three`
and `four`. The assignment of `y` belongs to another variable and is left
alone. A subdirectory of the path is not searched. The encoding of the
files does not matter: every file is read.

With `"*"` as the path, the whole source tree is walked, recursively, and
every file in it is scanned — including the ones whose name starts with `_`
or `.`. The configuration file `nejiloopfiles.json` itself is not read. A
wildcard other than `*` is not a wildcard: the path is used as it is.

### Files that are left alone

A file is read as bytes, and only the marker is replaced. The encoding of
the file does not matter: a Shift-JIS file and a PNG file are written back
with every byte but the marker as it was.

Sometimes even that is not wanted — a picture may happen to contain the
text `nejiloopfiles`. The reserved key `exclude` in the configuration file
lists the extensions that are left completely alone:

```json
{
	"lang": ["ja", "en"],
	"exclude": ["png", "jpg", "gif"]
}
```

A file with one of these extensions is copied byte for byte and is not read
by a lookup either. The extension is matched without regard to upper and
lower case, and the leading dot may be left out (`"png"` and `".png"` are
the same).

### The assignments that are collected (JSON rules)

Only the assignments whose key is the name of the variable are collected.
They are read as JSON (`"key": value`):

- strings are always in double quotes — that is what RFC 8259 says, and
  single quotes are not valid JSON, so they are not read
- keys must be quoted (`{"tagslug": "a"}`, not `{tagslug: "a"}`)
- the value of a collected assignment is a string or an array of strings. An
  object, a number, or anything else is an error (only `{"lookup": "path"}` in the configuration file may be an object)
- comments (`// …` and `/* … */`, the same notation as JSONC) are ignored:
  a commented-out assignment contributes no item, and the braces inside it do
  not affect any other line

The assignments of the other keys are left alone: their values are not read
at all. The `nejiloopfiles{...}` marker only removes its prefix and does not interpret the body either — see [Object assignments](#object-assignments) — so a JavaScript object with a number in it is fine as long as none of its keys matches a variable name.

## Marker syntax

| Notation | Expansion |
|---|---|
| `nejiloopfiles()` | the item of the innermost loop (`nejiloopfiles(lang)nejiloopfiles()test.txt` → `jajatest.txt`) |
| `nejiloopfiles(X)` | the current value of `X` (`nejiloopfiles(lang)` → `ja`) |
| `nejiloopfiles(...X)` | every item of `X` as a `"a","b"` list (`["nejiloopfiles(...lang)"]` becomes `["ja","en"]`: the outer quotes are dropped, so it dissolves into the string around it) |
| `nejiloopfiles{"x":"a"}` | the prefix only is removed; the body is left exactly as it is |
| `nejiloopfilesa` | `nejiloopfiles` (the escape; the trailing `a` is consumed as the marker. Use it for the word `nejiloopfiles` itself) |

Outside a loop, `nejiloopfiles(X)` has no current value: the first item of the variable is used, and nothing at all if the variable has no items.

### Object assignments

The `nejiloopfiles{"x":"a"}` prefix never interprets the body. Only the prefix is removed,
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
  Cartesian product; use an alias such as
  `nejiloopfiles(lang)/nejiloopfiles(lang2)` when you need one)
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
per language.

`compiled/ja/index.html`:

```html
<!DOCTYPE html><html lang="ja"><head><title>アケネＪ公式サイト</title></head></html>
```

`compiled/en/index.html`:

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
License, version 0.3 (MEPLv0.3)**. The full text is in `LICENSE.md`.

Copyright © 2026 アケネＪ / Akenejie

This software is provided “as is”, without warranty of any kind.

---

# nejiloopfiles (日本語)

皆さんは、1つのソースファイルから n 個のファイルを創ることってありますか？ プログラミング言語なら、amd64 と arm64、Linux と Windows と macOS 向けにビルドを出し分ける場面を思い浮かべると分かりやすいですね。

けれどそれは、クロスプラットフォーム対応のコンパイラやライブラリがあればの話です。では、そうした仕組みがない言語だったらどうしますか？ HTML や Markdown のようなマークアップ言語ならどうしますか？

**いっそ、ファイル名やフォルダ名にそのまま反復変数を入れてみませんか？**

`nejiloopfiles` は、展開元ツリーを出力ツリーへ展開するツールです。フォルダ名やファイル名に `nejiloopfiles(lang)` を含ませておくと、そこが `lang` の各要素に展開されたものがそれぞれ作成されます。あるいはファイル内のどこかに `nejiloopfiles(lang)` を書いておくと、そこは現在の値になります。

```text
src/nejiloopfiles(lang)/index.html     ← lang = ["ja", "en"]
  ↓ nejiloopfiles --input src --output out
out/ja/index.html
out/en/index.html
```

このツールは「nejiloopfiles」という文字列が含まれる部分以外、対象ファイルの構文を解析しません。条件分岐や不要なコードの削除も行わず、変数の値を渡すだけに徹しています。中身の出し分けは Pug や Readmix、LaTeX のような mixin・マクロ・分岐を持つ言語側に任せつつ、どの言語でもまったく同じマーカーが使えます。繰り返すためのデータも、ツリーの中に書かれたものそのものです。

あくまで単純な展開ツールであり、何を展開するか、結果を何でコンパイルするか、どこへ出力するかには一切関与しません。

## コンセプト

- **データはツリーの中に置く**: 変数は展開元ツリーのルートにある `nejiloopfiles.json` で定義し、各要素の値は実際に使う場所の近くに記述します
- **マーカーがループそのもの**: フォルダ名やファイル名に `nejiloopfiles(lang)` と書けば「`lang` の要素数だけ繰り返す」、ファイルの中に書けば「ここに現在の値を入れる」という意味になります
- **それ以外は何も変えない**: ファイルを勝手に書き換えたり、オブジェクトを整形したり、中身を推測したりはしません。置き換わるのはマーカー部分だけで、その前後のバイト列は元のまま維持されます
- **言語に依存しない**: 対象ファイルの文法を解析しません。展開後の値がその言語で何を意味するかは、その言語側に委ねます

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

展開元ツリーを出力ツリーへ展開します。フォルダ名・ファイル名に `nejiloopfiles(X)` マーカーがあれば変数の要素数だけ展開され、ファイル内のマーカーはその値に置換されます。それ以外はそのままコピーされます。ファイルはバイト列として読み込み、マーカーの部分だけを置換するため、文字コードは問いません。

出力先ディレクトリが存在しない場合は自動で作成されますが、既存の中身が空にされることはありません。同名のファイルは上書きされ、既存のフォルダには中身がマージされます。前回の実行から残っているファイルもそのまま残ります。

未定義の変数、不正な形式の設定ファイル、見つからない `lookup` パスがあるとエラーとなり、stderr に出力したうえでステータス 1 で終了します。

## 設定

`<input>/nejiloopfiles.json` で変数を定義します。この設定ファイル自体は出力ツリーへコピーされません。

```json
{
	"lang": ["ja", "en"],
	"lang2": "nejiloopfiles(...lang)",
	"tagslug": {"lookup": "nejiloopfiles(lang)/article"}
}
```

| 形式 | 意味 |
|---|---|
| `"X": ["a","b"]` | 固定の要素リスト（2回ループ）。要素がスプレッドマーカー（`"nejiloopfiles(...Y)"`）の場合は、`Y` の要素が展開されます |
| `"X": "nejiloopfiles(...Y)"` | `Y` の要素を参照（エイリアス） |
| `"X": "ただの文字列"` | その文字列 1 つだけ（同名の変数があっても参照にはなりません） |
| `"X": {"lookup": "path"}` | 指定パス（ファイルまたはディレクトリ）内の `nejiloopfiles{"x":"a"}` 代入から要素を集めます。値にはパスの配列も書けます。詳細は [lookup が集めるもの](#lookup-が集めるもの) を参照してください |
| `"exclude": ["png","jpg"]` | 予約キー。この拡張子のファイルは触らずそのまま出力します。詳細は [触らないファイル](#触らないファイル) を参照してください |

設定ファイル自体は展開対象ではありません。値はそのまま読み込まれ、展開されるのはツリーだけです。

- 値にスプレッドマーカーを書くと別の変数を参照できます。たとえば `"lang2": "nejiloopfiles(...lang)"` は `lang` のエイリアスになります
- 配列にはリテラルとスプレッドマーカーを混在させられます。たとえば `"hoge": ["nejiloopfiles(...lang)", "nejiloopfiles(...tagslug)"]` は `"ja"`、`"en"`、`"self-intro"`、`"dev-diary"` の4つになります
- 設定ファイル内で使えるのはスプレッドマーカーだけです。設定ファイルの外では `nejiloopfiles(lang)` はリストではなく単一の値を表すため、`"lang2": "nejiloopfiles(lang)"` や `"hoge": ["nejiloopfiles(lang)"]` はエラーになります
- 変数名をそのまま書いても参照にはなりません。`"lang2": "lang"` は `"lang"` という文字列 1 つとして扱われます
- `lookup` のパスは展開元ツリーのルートを起点とし、**展開前のパスをそのまま**指定します。パス内のマーカーは単なるフォルダ名・ファイル名の一部として扱われるため、`nejiloopfiles(lang)/article` は展開元ツリーにあるマーカー付きのフォルダを指します。`"*"` を指定すると、展開元ツリー内のすべてのファイルを走査します

エイリアスは、2つ目の反復変数を追加したいときに使います。

```json
{
	"lang": ["ja", "en"],
	"lang2": "nejiloopfiles(...lang)"
}
```

この設定で `nejiloopfiles(lang)/nejiloopfiles(lang2)` と書くと、`ja/ja`、`ja/en`、`en/ja`、`en/en` の4通りが生成されます。同じ変数を1つのパスに2回使った場合は、同じ値が2回入ります。

### lookup が集めるもの

`lookup` に指定するパスはファイルでもディレクトリでもかまいません。展開元ツリー（`nejiloopfiles.json` があるディレクトリ）のルートを起点とし、展開前のパスをそのまま使います。値にはパスの配列も書けます（その場合はすべて読み込みます）。

パスがディレクトリの場合は、その中にあるすべてのファイルを読み込みます。ファイル内の `nejiloopfiles{...}` 代入をすべて調べ、キーが変数名と一致した値がその変数の要素として追加されます。

```text
src/lookup/
	a.txt     ← nejiloopfiles{ "x": "one" }, nejiloopfiles{ "x": "two" }
	b.txt     ← nejiloopfiles{ "x": ["three", "four"] }, nejiloopfiles{ "y": "…" }
```

`"x": {"lookup": "lookup"}` とした場合、`x` の要素は `one`、`two`、`three`、`four` になります。`y` の代入は別の変数用なので無視されます。なお、サブディレクトリ内は探索せず、ファイルの文字コードは問いません（すべてのファイルを読み込みます）。

パスに `"*"` を指定した場合は、展開元ツリー全体を再帰的に走査し、その中のすべてのファイルを読みます（`_` や `.` で始まるファイルも読みます）。設定ファイル `nejiloopfiles.json` 自身は読みません。`*` 以外のワイルドカードはワイルドカードではなく、パスそのままとして扱われます。

### 触らないファイル

ファイルはバイナリとして読み込み、`nejiloopfiles` が含まれる部分だけを置換します。文字コードは問いません。Shift-JIS のファイルでも PNG のファイルでも、関係のないバイトはそのまま出力されます。

そのため、ファイルの種類によって `nejiloopfiles` を置換したくない場合（画像の中に `nejiloopfiles` に相当するバイト列が偶然入っている場合など）は、設定ファイルの予約キー `exclude` に、置換対象としたくない拡張子を書きます。

```json
{
	"lang": ["ja", "en"],
	"exclude": ["png", "jpg", "gif"]
}
```

この拡張子のファイルは 1 バイトも変えずそのままコピーされ、`lookup` でも読みません。拡張子の大文字小文字は区別せず、先頭のドットは省略できます（`"png"` と `".png"` は同じです）。

### 収集される代入の書き方（JSON 規則）

収集されるのは、キーが変数名と一致する代入だけです。それらは JSON（`"key": value`）として読み取られます。

- 文字列は必ずダブルクォーテーション `"` で囲みます（RFC 8259 の JSON 仕様に従うため、シングルクォーテーション `'…'` は不正として読み込まれません）
- キーは必ず引用符で囲みます（例：`{"tagslug": "a"}`）
- 収集される代入の値は文字列または文字列の配列です。オブジェクトや数値など、それ以外はエラーになります（設定ファイルの `{"lookup": "path"}` だけは特別にオブジェクトを使えます）
- コメント（JSONC と同様の `// …` および `/* … */`）は無視されます。コメントアウトされた代入は要素として収集されず、その中の波括弧が他の行に影響することもありません

ほかのキーの代入はそのまま残ります（値は読みません）。また、接頭辞だけを取り除く使い方（[オブジェクト代入](#オブジェクト代入)）は本体を解釈しないので、JavaScript のオブジェクトのように数値を含む中身でも、キーが変数名と一致しなければ問題ありません。

## マーカーの記法

| 記法 | 展開結果 |
|---|---|
| `nejiloopfiles()` | 最も内側のループの現在の値（例：`nejiloopfiles(lang)nejiloopfiles()test.txt` → `jajatest.txt`） |
| `nejiloopfiles(X)` | `X` の現在の値（例：`nejiloopfiles(lang)` → `ja`） |
| `nejiloopfiles(...X)` | `X` の全要素を `"a","b"` 形式で展開（`["nejiloopfiles(...lang)"]` → `["ja","en"]`。外側の引用符が外れて、そのまま文字列の中に展開されます） |
| `nejiloopfiles{"x":"a"}` | 接頭辞だけを取り除き、中身は一切解釈せずそのまま残します |
| `nejiloopfilesa` | `nejiloopfiles`（エスケープ記法。末尾の `a` が消費されて `nejiloopfiles` という語そのものになります。`nejiloopfiles` と文字通りに書きたいときに使います） |

ループの外（反復変数として使われていない場所）で `nejiloopfiles(X)` と書いた場合、現在の値は存在しないため、その変数の最初の値が入ります（要素が 0 件のときは空になります）。

### オブジェクト代入

`nejiloopfiles{"x":"a"}` は接頭辞を取り除くだけで、中身のテキストを一切解釈しません。そのため展開後も、元の言語として正しいコードのまま残ります。

```js
const user = nejiloopfiles{
  "name": "Taro",
  "age": 28,
  "skills": ["Pug", "HTML", "CSS"]
};
```

これは次のように展開されます。

```js
const user = {
  "name": "Taro",
  "age": 28,
  "skills": ["Pug", "HTML", "CSS"]
};
```

接頭辞以外には手を加えていないため、`user.name` や `user.skills` といった参照もそのまま動作します。

### 例

展開元ツリーの例です。

```text
src/
	nejiloopfiles.json                       ← 変数定義
	nejiloopfiles(lang)/
		index.html
		article/
			self-intro.html                    ← nejiloopfiles{ "tagslug": "self-intro" }
			dev-diary.html                     ← nejiloopfiles{ "tagslug": "dev-diary" }
		tags/
			nejiloopfiles(tagslug).html        ← tagslug の要素ごとに生成されるファイル
```

`src/nejiloopfiles.json`:

```json
{
	"lang": ["ja", "en"],
	"tagslug": {"lookup": "nejiloopfiles(lang)/article"}
}
```

`src/nejiloopfiles(lang)/article/self-intro.html` — `lookup` が拾うのはこの代入です。

```html
<article>
	<h1>自己紹介</h1>
	<!-- nejiloopfiles{ "tagslug": "self-intro" } -->
</article>
```

`src/nejiloopfiles(lang)/tags/nejiloopfiles(tagslug).html` — 要素ごとに繰り返されるファイルです。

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

- `lookup` が展開元ツリーの `nejiloopfiles(lang)/article` を走査し、それらのファイル内の代入から `tagslug` の要素を2つ集めたため、ループは2回実行されました
- `lang` のループが `ja/` と `en/` を作成し、その配下のファイルは両方にコピーされます
- ファイル名のマーカーは各要素の値に、ファイル内容のマーカーは現在の値に置き換えられます
- 記事は両方の言語にコピーされ、`nejiloopfiles.json` はコピーされません
- 同じ変数を1つのパスに2回使うと、同じ値が2回入ります（直積にはなりません。直積が必要な場合は `nejiloopfiles(lang)/nejiloopfiles(lang2)` のように別変数を用意します）
- 隠しファイルや `_` で始まるものも含め、すべてのフォルダ・ファイルが対象になります。置き換わるのはマーカーだけです

### Pug との組み合わせ

このツールはファイルがどの言語で書かれているかを関知しません。マーカーを置き換えるだけなので、その言語として正しいコードのまま残ります。

```text
src/
	_common.pug                          ← ミックスインは手で書く
	nejiloopfiles(lang)/
		index.html.pug
```

`src/_common.pug` — `+ja` は日本語のときだけ、`+en` は英語のときだけブロックを出力します。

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

展開するとマーカーが現在の値に置き換わり、ファイルは Pug のまま残ります。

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

あとは Pug でコンパイルすれば、言語ごとの HTML ページになります。

`compiled/ja/index.html`:

```html
<!DOCTYPE html><html lang="ja"><head><title>アケネＪ公式サイト</title></head></html>
```

`compiled/en/index.html`:

```html
<!DOCTYPE html><html lang="en"><head><title>Akenejie Official Site</title></head></html>
```

`nejiloopfiles` は Pug を一切解釈していません。マーカーの位置にそれぞれの値を差し込んだだけです。日本語と英語でタイトルが切り替わるのは、`_common.pug` のミックスインで出し分けているからです。

## ビルド

外部の依存関係はありません。Rust だけで動きます。

```sh
cargo build --release
cargo test
```

バイナリは `target/release/nejiloopfiles` に出力されます。

## ライセンス

本リポジトリは **物理的等価交換パブリックライセンス バージョン 0.3（MEPLv0.3）** の下でライセンスされています。全文は `LICENSE.md` に収録しています。

Copyright © 2026 アケネＪ / Akenejie

本ソフトウェアは「現状のまま（AS IS）」無保証で提供されます。
