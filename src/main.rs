// ======================================================================
// nejiloopfiles — 「現れたデータのぶんだけ繰り返す」展開ツール。
//
//   --input <dir> --output <dir>
//
//   変数は --input ルートの nejiloopfiles.json で定義する。
//   この設定ファイルは展開の対象にせず、値はそのまま読む。
//       "X": ["a","b"]                 … 固定アイテム。要素が Spread マーカー
//           （"nejiloopfiles(...Y)"）なら Y のアイテムにSpreadする。
//           単一のマーカー（"nejiloopfiles(Y)"）はここでは使えない
//       "X": "nejiloopfiles(...Y)"      … Y のアイテム（エイリアス）。
//           それ以外の文字列はそのままの値 1 つ。
//           単一のマーカー（"nejiloopfiles(Y)"）はここでは使えない
//       "X": {"lookup": [...]}         … 入力ルート起点のパス（単一ファイル
//           またはディレクトリ）のテキストファイルを全文検索して、
//           nejiloopfiles{"X":"a"} のような代入から
//           アイテムを集める。文字列として読めないファイルは対象外。
//           パスは展開前のものを指定する（マーカーはただのフォルダ名）。
//           "*" で入力ツリー内全ファイルを走査する。
//
//   動作: --output のディレクトリへツリーを展開する。
//       nejiloopfiles(X) フォルダはアイテムごとのサブツリーに、
//       nejiloopfiles(X)<拡張子> はアイテムごとのファイルになる
//       （置かれた場所に <アイテム><尾> で並ぶ）。
//       ファイル内容の変換は:
//           nejiloopfiles()    → いちばん内側のループのアイテム
//           nejiloopfiles(X)   → X の現在値（ひとつのパスに同じ変数は
//                                1 度しか使えないので曖昧さなし。
//                                2 度使うと同じ値が 2 回入る）
//           nejiloopfiles(...X) → X の全アイテムの "a","b" 形式リスト
//                                （引用符は外側だけ。文字列の中に溶ける）
//           nejiloopfiles{"X":"a"} → 接頭辞を消すだけ（中身はそのまま）
//       すべてのファイル・フォルダ（隠しファイル・_ 始まりも含む）は
//       そのまま展開する。ファイル名・内容が変わるのはマーカーだけ。
//       設定ファイル nejiloopfiles.json は展開先には含めない。
// ======================================================================
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

// ---------- ユーティリティ ----------

// 文字列リテラル（"..."）を読む。閉じ引用符の次の位置を返す。
// エスケープ（\"）は文字列の一部としてそのまま残す。
fn read_quoted(b: &[char], start: usize) -> Option<(String, usize)> {
	let mut i = start + 1;
	let mut s = String::new();
	while i < b.len() {
		let c = b[i];
		if c == '\\' && i + 1 < b.len() {
			s.push(c);
			s.push(b[i + 1]);
			i += 2;
			continue;
		}
		if c == '"' {
			return Some((s, i + 1));
		}
		s.push(c);
		i += 1;
	}
	None
}

// 配列 [ ... ] の閉じ括弧を探す（文字列内の ] は無視）
fn find_array_end(b: &[char], start: usize) -> Option<usize> {
	let mut i = start + 1;
	while i < b.len() {
		match b[i] {
			'"' => {
				let (_, next) = read_quoted(b, i)?;
				i = next;
			}
			']' => return Some(i),
			_ => i += 1,
		}
	}
	None
}

// オブジェクト { ... } の閉じ括弧を探す（文字列内の波括弧は無視）
fn find_object_end(b: &[char], start: usize) -> Option<usize> {
	let mut depth = 0;
	let mut i = start;
	while i < b.len() {
		match b[i] {
			'"' => {
				let (_, next) = read_quoted(b, i)?;
				i = next;
				continue;
			}
			'{' => depth += 1,
			'}' => {
				depth -= 1;
				if depth == 0 {
					return Some(i);
				}
			}
			_ => {}
		}
		i += 1;
	}
	None
}

// 配列 [ ... ] の要素を取り出す（文字列内の , ] は区切りにしない）
fn array_items(s: &str) -> Vec<String> {
	let b: Vec<char> = s.chars().collect();
	let mut out = Vec::new();
	let mut i = 0;
	while i < b.len() {
		match b[i] {
			'[' => i += 1,
			']' => break,
			'"' => match read_quoted(&b, i) {
				Some((val, next)) => {
					out.push(val);
					i = next;
				}
				None => break,
			},
			',' | ' ' | '\t' | '\n' | '\r' => i += 1,
			_ => {
				let s0 = i;
				while i < b.len() && !matches!(b[i], ',' | ']' | ' ' | '\t' | '\n' | '\r') {
					i += 1;
				}
				let v: String = b[s0..i].iter().collect();
				if !v.is_empty() {
					out.push(v);
				}
			}
		}
	}
	out
}

// コメントを取り除いたコード部分だけを残す（in_block は /* … */ の継続状態）
fn strip_comments(line: &str, in_block: &mut bool) -> String {
	let b: Vec<char> = line.chars().collect();
	let mut out = String::new();
	let mut i = 0;
	while i < b.len() {
		if *in_block {
			if b[i] == '*' && i + 1 < b.len() && b[i + 1] == '/' {
				*in_block = false;
				i += 2;
				continue;
			}
			i += 1;
			continue;
		}
		if b[i] == '"' {
			match read_quoted(&b, i) {
				Some((val, next)) => {
					out.push('"');
					out.push_str(&val);
					out.push('"');
					i = next;
					continue;
				}
				None => break,
			}
		}
		if b[i] == '/' && i + 1 < b.len() {
			if b[i + 1] == '/' {
				break;
			}
			if b[i + 1] == '*' {
				*in_block = true;
				i += 2;
				continue;
			}
		}
		out.push(b[i]);
		i += 1;
	}
	out
}

// 1 行にある「nejiloopfiles{ … }」をすべて取り出す。
// 1 行に複数書いても全部集める。
fn nejiloop_objects(line: &str) -> Vec<String> {
	let b: Vec<char> = line.chars().collect();
	let mark: Vec<char> = "nejiloopfiles{".chars().collect();
	let mut out: Vec<String> = Vec::new();
	let mut i = 0;
	while i + mark.len() <= b.len() {
		if b[i..i + mark.len()] == mark[..] {
			let start = i + "nejiloopfiles".len();
			if let Some(end) = find_object_end(&b, start) {
				out.push(b[start..=end].iter().collect());
				i = end + 1;
				continue;
			}
		}
		i += 1;
	}
	out
}

fn parse_pairs(obj: &str) -> Vec<(String, String)> {
	let b: Vec<char> = obj.chars().collect();
	let mut out = Vec::new();
	let mut i = 0;
	while i < b.len() {
		if b[i] != '"' {
			i += 1;
			continue;
		}
		let Some((key, next)) = read_quoted(&b, i) else {
			break;
		};
		i = next;
		while i < b.len() && b[i] != ':' {
			i += 1;
		}
		if i >= b.len() {
			break;
		}
		i += 1;
		while i < b.len() && matches!(b[i], ' ' | '\t' | '\n' | '\r') {
			i += 1;
		}
		if i < b.len() && b[i] == '"' {
			if let Some((val, next)) = read_quoted(&b, i) {
				out.push((key, format!("\"{}\"", val)));
				i = next;
				continue;
			}
			break;
		} else if i < b.len() && b[i] == '[' {
			if let Some(end) = find_array_end(&b, i) {
				out.push((key, b[i..=end].iter().collect()));
				i = end + 1;
				continue;
			}
			break;
		} else if i < b.len() && b[i] == '{' {
			if let Some(end) = find_object_end(&b, i) {
				out.push((key, b[i..=end].iter().collect()));
				i = end + 1;
				continue;
			}
			break;
		} else {
			// 数値や true / false / null ���GES 値
			let start = i;
			while i < b.len() && !matches!(b[i], ',' | '}' | ']') {
				i += 1;
			}
			let text: String = b[start..i].iter().collect();
			let text = text.trim().to_string();
			if !text.is_empty() {
				out.push((key, text));
			}
		}
	}
	out
}

fn push_unique(v: &mut Vec<String>, s: String) {
	if !v.iter().any(|x| x == &s) {
		v.push(s);
	}
}

fn mkdir_parent(p: &Path) {
	if let Some(parent) = p.parent() {
		fs::create_dir_all(parent).unwrap();
	}
}

// ---------- 変数の定義と解決 ----------

#[derive(Clone)]
enum VarDef {
	Array(Vec<String>),
	Alias(String),
	Scan(Vec<String>),
}

struct State {
	input: PathBuf,
	defs: HashMap<String, VarDef>,
	resolved: HashMap<String, Vec<String>>,
	visiting: Vec<String>,
	pairs: HashMap<PathBuf, Vec<(String, String)>>,
	// 触らない拡張子（設定の予約キー "exclude"）
	exclude: HashSet<String>,
}

// ファイルの拡張子が除外リストにあるか（拡張子なしは対象外）
fn is_excluded(st: &State, p: &Path) -> bool {
	let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
	match name.rsplit_once('.') {
		Some((_, ext)) => st.exclude.contains(&ext.to_lowercase()),
		None => false,
	}
}

// 文字列が「変数を参照するマーカー」なら中の変数名を返す
// （"nejiloopfiles(lang)" → Some("lang")、それ以外は None）
// Spread 形（"nejiloopfiles(...lang)"）はここでは扱わない
fn marker_var(s: &str) -> Option<String> {
	let inner = s.strip_prefix("nejiloopfiles(")?;
	let name = inner.strip_suffix(')')?;
	if name.is_empty() || name.contains(')') || name.contains('(') {
		return None;
	}
	Some(name.to_string())
}

// 文字列が「変数の全アイテムを展開するマーカー」なら中の変数名を返す
// （"nejiloopfiles(...lang)" → Some("lang")、それ以外は None）
fn marker_var_spread(s: &str) -> Option<String> {
	let inner = s.strip_prefix("nejiloopfiles(")?;
	let name = inner.strip_suffix(')')?;
	let name = name.strip_prefix("...")?;
	if name.is_empty() || name.contains(')') || name.contains('(') {
		return None;
	}
	Some(name.to_string())
}

// 設定ファイル中の参照の分類
#[derive(PartialEq, Debug)]
enum RefKind {
	Literal,
	Spread(String),
	Unsupported,
}

// 設定ファイル中の文字列がどう解釈されるか
//   "nejiloopfiles(...X)" … X のアイテム（Spread マーカー）
//   "nejiloopfiles(X)"    … ここでは使えない（単一の形は値 1 つを表す）
//   それ以外             … その文字列そのもの
fn classify_ref(s: &str) -> RefKind {
	if let Some(v) = marker_var_spread(s) {
		RefKind::Spread(v)
	} else if marker_var(s).is_some() {
		RefKind::Unsupported
	} else {
		RefKind::Literal
	}
}

fn resolve(st: &mut State, name: &str) -> Vec<String> {
	if let Some(v) = st.resolved.get(name) {
		return v.clone();
	}
	if st.visiting.iter().any(|x| x == name) {
		fail(format!("variable cycle — {}", name));
	}
	let def = match st.defs.get(name) {
		Some(d) => d.clone(),
		None => fail(format!("unknown variable \"{}\"", name)),
	};
	st.visiting.push(name.to_string());
	let items = match def {
		// エイリアス。中身が Spread マーカー（nejiloopfiles(...X)）なら
		// X のアイテム、それ以外はそのままの文字列 1 つ。
		// 単一のマーカー（nejiloopfiles(X)）はここでは使えない
		VarDef::Alias(target) => match classify_ref(&target) {
			RefKind::Spread(v) => resolve(st, &v),
			RefKind::Unsupported => {
				fail(format!(
					"nejiloopfiles(X) in the configuration is not supported — use nejiloopfiles(...X) — {}",
					target
				));
			}
			RefKind::Literal => vec![target.clone()],
		},
		// 配列。要素が Spread マーカー（nejiloopfiles(...X)）ならその変数の
		// アイテムにSpreadし、そうでなければその文字列。
		// 単一のマーカー（nejiloopfiles(X)）はここでは使えない
		VarDef::Array(v) => {
			let mut items = Vec::new();
			for it in &v {
				match classify_ref(it) {
					RefKind::Spread(v) => {
						for sub in resolve(st, &v) {
							push_unique(&mut items, sub);
						}
					}
					RefKind::Unsupported => {
						fail(format!(
							"nejiloopfiles(X) in an array is not supported — use nejiloopfiles(...X) — {}",
							it
						));
					}
					RefKind::Literal => push_unique(&mut items, it.clone()),
				}
			}
			items
		}
		VarDef::Scan(lookups) => {
			let mut items = Vec::new();
			for d in &lookups {
				if d == "*" {
					let mut all: Vec<PathBuf> = Vec::new();
					collect_files(&st.input, &mut all);
					all.sort();
					for f in &all {
						scan_file(st, f, name, &mut items);
					}
				} else {
					// lookup のパスは入力ルート起点。展開前のパス（入力ツリーを
					// そのまま見たもの）を指定するので、マーカーはただの
					// フォルダ名・ファイル名の一部になる
					let input = st.input.clone();
					scan_path(st, &input.join(d), name, &mut items);
				}
			}
			items
		}
	};
	st.visiting.retain(|x| x != name);
	st.resolved.insert(name.to_string(), items.clone());
	items
}

// 設定ファイル自身はツリーの一部ではない。lookup でも読まない
fn is_config_file(p: &Path) -> bool {
	p.file_name()
		.map(|n| n == "nejiloopfiles.json")
		.unwrap_or(false)
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
	for e in fs::read_dir(dir).unwrap().filter_map(|e| e.ok()) {
		let p = e.path();
		if p.is_dir() {
			collect_files(&p, out);
		} else if !is_config_file(&p) {
			out.push(p);
		}
	}
}

// 名前のマーカー
enum NamePart {
	Text(String),
	Marker(String),
}

// 名前の中のマーカーを分解する。マーカーは名前のどこにあってもよい
fn parse_name(name: &str) -> Vec<NamePart> {
	let mut parts: Vec<NamePart> = Vec::new();
	let mut rest = name;
	loop {
		let Some(i) = rest.find("nejiloopfiles(") else {
			parts.push(NamePart::Text(rest.to_string()));
			break;
		};
		if i > 0 {
			parts.push(NamePart::Text(rest[..i].to_string()));
		}
		let after = &rest[i + "nejiloopfiles(".len()..];
		match after.find(')') {
			Some(j) => {
				parts.push(NamePart::Marker(after[..j].trim().to_string()));
				rest = &after[j + 1..];
			}
			None => {
				parts.push(NamePart::Text(rest[i..].to_string()));
				break;
			}
		}
	}
	parts
}

// .loopvar のループ変数をTemps item で埋め、ほかのマーカーを現在値に
// 置き換えた名前を作る
fn expand_name(
	parts: &[NamePart],
	loopvar: &str,
	item: &str,
	stack: &[(String, String)],
	resolved: &HashMap<String, Vec<String>>,
) -> String {
	let mut out = String::new();
	let mut loop_done = false;
	for part in parts {
		match part {
			NamePart::Text(t) => out.push_str(t),
			NamePart::Marker(var) => {
				if !loop_done && var == loopvar {
					loop_done = true;
					out.push_str(item);
				} else if var.is_empty() {
					// いちばん内側のループのアイテム
					if let Some((_, v)) = stack.iter().rev().next_back() {
						out.push_str(v);
					}
				} else {
					let current = stack
						.iter()
						.rev()
						.find(|(k, _)| k == var)
						.map(|(_, v)| v.clone())
						.unwrap_or_else(|| {
							resolved
								.get(var)
								.and_then(|v| v.first().cloned())
								.unwrap_or_default()
						});
					out.push_str(&current);
				}
			}
		}
	}
	out
}

// 代入の値は文字列か配列だけ。オブジェクトや数値はエラー
fn assignment_value_error(key: &str, value: &str, place: &str) -> Option<String> {
	// 文字列は引用符つきで返っている。配列は '[' で始まる
	if value.starts_with('"') || value.starts_with('[') {
		None
	} else {
		Some(format!(
			"the value of \"{}\" must be a string or an array — {}",
			key, place
		))
	}
}

fn scan_file(st: &mut State, p: &Path, varname: &str, items: &mut Vec<String>) {
	let cached = st.pairs.get(p).cloned();
	let pairs = match cached {
		Some(v) => v,
		None => {
			// 文字コードは問わない。失われた文字は失われたままにする
			let src = match fs::read(p) {
				Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
				Err(e) => fail(format!("{}: {}", p.display(), e)),
			};
			let mut pairs: Vec<(String, String)> = Vec::new();
			let mut in_block = false;
			for line in src.lines() {
				// コメント（// … と /* … */）は集計しない。文字列内の //
				// や波括弧はコメント扱いにしない。
				let code = strip_comments(line, &mut in_block);
				for obj in nejiloop_objects(&code) {
					for (k, v) in parse_pairs(&obj) {
						pairs.push((k, v));
					}
				}
			}
			st.pairs.insert(p.to_path_buf(), pairs.clone());
			pairs
		}
	};
	for (k, v) in &pairs {
		if k == varname {
			// 集められるのはキーが変数名と一致する代入だけ。
			// その値の型は文字列か配列でなければならない
			if let Some(e) = assignment_value_error(k, v, &p.display().to_string()) {
				fail(e);
			}
			collect_value(v, items);
		}
	}
}

// lookup のパスはファイルでもディレクトリでもよい
fn scan_path(st: &mut State, p: &Path, varname: &str, items: &mut Vec<String>) {
	if p.is_dir() {
		scan_dir(st, p, varname, items);
	} else if !is_excluded(st, p) && !is_config_file(p) {
		scan_file(st, p, varname, items);
	}
}

fn scan_dir(st: &mut State, dir: &Path, varname: &str, items: &mut Vec<String>) {
	if !dir.is_dir() {
		fail(format!(
			"lookup not found — {} ({})",
			dir.display(),
			varname
		));
	}
	let mut files: Vec<PathBuf> = fs::read_dir(dir)
		.unwrap()
		.filter_map(|e| e.ok())
		.map(|e| e.path())
		.filter(|p| p.is_file())
		.collect();
	files.sort();
	for p in files {
		if is_excluded(st, &p) || is_config_file(&p) {
			continue;
		}
		scan_file(st, &p, varname, items);
	}
}

fn collect_value(v: &str, items: &mut Vec<String>) {
	if v.starts_with('[') {
		for it in array_items(v) {
			push_unique(items, it);
		}
	} else {
		push_unique(items, v.trim_matches('"').to_string());
	}
}

// ---------- ファイル内容の変換 ----------

fn transform(
	content: &[u8],
	resolved: &HashMap<String, Vec<String>>,
	stack: &[(String, String)],
) -> Vec<u8> {
	let mut out: Vec<u8> = Vec::new();
	let mut i = 0;
	while i < content.len() {
		if content[i..].starts_with(b"nejiloopfiles(") {
			let start = i + "nejiloopfiles(".len();
			let Some(rel) = content[start..].iter().position(|&c| c == b')') else {
				out.extend_from_slice(&content[i..]);
				break;
			};
			let varname = String::from_utf8_lossy(&content[start..start + rel])
				.trim()
				.to_string();
			if varname.is_empty() {
				match stack.last() {
					Some((_, item)) => {
						out.extend_from_slice(item.as_bytes());
						i = start + rel + 1;
					}
					None => fail("nejiloopfiles(): no loop context".to_string()),
				}
			} else if let Some(listname) = varname.strip_prefix("...") {
				let items = resolved.get(listname).cloned().unwrap_or_default();
				// 引用符つきの/items を「",」で繋ぎ、両端の引用符を外す。
				// 文字列の中に溶けて "a","b" のようになる
				let list = items
					.iter()
					.map(|x| format!("\"{}\"", x))
					.collect::<Vec<_>>()
					.join(",");
				let list = if list.len() >= 2 {
					&list[1..list.len() - 1]
				} else {
					""
				};
				out.extend_from_slice(list.as_bytes());
				i = start + rel + 1;
			} else {
				// 変数の現在値。ループの外では最初に見つかった値（なければ空）
				let current = stack
					.iter()
					.rev()
					.find(|(k, _)| k == &varname)
					.map(|(_, v)| v.clone())
					.unwrap_or_else(|| {
						resolved
							.get(&varname)
							.and_then(|v| v.first().cloned())
							.unwrap_or_default()
					});
				out.extend_from_slice(current.as_bytes());
				i = start + rel + 1;
			}
		} else if content[i..].starts_with(b"nejiloopfiles{") {
			// 変数代入として出力（接頭辞だけを消す。中身はそのまま）
			let start = i + "nejiloopfiles".len();
			let Some(rel) = content[start..].iter().position(|&c| c == b'}') else {
				out.extend_from_slice(&content[i..]);
				break;
			};
			out.extend_from_slice(&content[start..start + rel + 1]);
			i = start + rel + 1;
		} else if content[i..].starts_with(b"nejiloopfilesa") {
			out.extend_from_slice(b"nejiloopfiles");
			i += "nejiloopfilesa".len();
		} else {
			out.push(content[i]);
			i += 1;
		}
	}
	out
}

// ---------- 展開 ----------

fn expand_escape_name(name: &str) -> Option<String> {
	name.strip_prefix("nejiloopfilesa")
		.map(|rest| format!("nejiloopfiles{}", rest))
}

fn expand(st: &mut State, dir: &Path, out: &Path, stack: &[(String, String)]) {
	fs::create_dir_all(out).unwrap();
	let mut entries: Vec<PathBuf> = fs::read_dir(dir)
		.unwrap()
		.filter_map(|e| e.ok())
		.map(|e| e.path())
		.collect();
	entries.sort();
	for entry in entries {
		let name = entry.file_name().unwrap().to_string_lossy().to_string();
		if name == "nejiloopfiles.json" {
			continue;
		}
		// ファイル名・フォルダ名のエスケープ
		if let Some(escaped) = expand_escape_name(&name) {
			let dst = out.join(&escaped);
			if entry.is_dir() {
				expand(st, &entry, &dst, stack);
			} else {
				mkdir_parent(&dst);
				fs::copy(&entry, &dst).unwrap();
			}
			continue;
		}
		let parts = parse_name(&name);
		let loopvar = parts.iter().find_map(|p| match p {
			NamePart::Marker(v) if !v.is_empty() => Some(v.clone()),
			_ => None,
		});
		let Some(loopvar) = loopvar else {
			// ループのないフォルダ/ファイル（マーカーがあれば現在値に展開）
			let new_name = expand_name(&parts, "", "", stack, &st.resolved);
			if fs::metadata(&entry).unwrap().is_dir() {
				expand(st, &entry, &out.join(&new_name), stack);
			} else {
				let bytes = match fs::read(&entry) {
					Ok(b) => b,
					Err(e) => fail(format!("{}: {}", entry.display(), e)),
				};
				let dst = out.join(&new_name);
				mkdir_parent(&dst);
				// 除外した拡張子は中身を触らずそのまま写す
				let body = if is_excluded(st, &entry) {
					bytes
				} else {
					transform(&bytes, &st.resolved, stack)
				};
				fs::write(&dst, body).unwrap();
			}
			continue;
		};
		// 同じ変数が外側のループにあるなら、その値と同じ値だけになる
		let items: Vec<String> = match stack.iter().rev().find(|(k, _)| k == &loopvar) {
			Some((_, v)) => vec![v.clone()],
			None => resolve(st, &loopvar),
		};
		let meta = fs::metadata(&entry).unwrap();
		if meta.is_dir() {
			// ループフォルダ: アイテムぶんサブツリーを展開する
			for item in &items {
				let mut sub_stack: Vec<(String, String)> = stack.to_vec();
				sub_stack.push((loopvar.clone(), item.clone()));
				let new_name = expand_name(&parts, &loopvar, item, &sub_stack, &st.resolved);
				let item_out = out.join(&new_name);
				// ループフォルダ自身の中身を展開する（親フォルダではなく）
				expand(st, &entry, &item_out, &sub_stack);
			}
		} else {
			// ループファイル: アイテムぶん出力（置かれた場所に <アイテム><残り>）
			let bytes = match fs::read(&entry) {
				Ok(b) => b,
				Err(e) => fail(format!("{}: {}", entry.display(), e)),
			};
			for item in &items {
				let mut sub_stack: Vec<(String, String)> = stack.to_vec();
				sub_stack.push((loopvar.clone(), item.clone()));
				let new_name = expand_name(&parts, &loopvar, item, &sub_stack, &st.resolved);
				let dst = out.join(&new_name);
				mkdir_parent(&dst);
				// 除外した拡張子は中身を触らずそのまま写す
				let body = if is_excluded(st, &entry) {
					bytes.clone()
				} else {
					transform(&bytes, &st.resolved, &sub_stack)
				};
				fs::write(&dst, body).unwrap();
			}
		}
	}
}

// ---------- 出発 ----------

const VERSION: &str = env!("CARGO_PKG_VERSION");

// エラーは整形して終了する（Rust の panic 出力は出さない）
fn fail(msg: String) -> ! {
	eprintln!("nejiloopfiles: {}", msg);
	std::process::exit(1);
}

fn usage() -> String {
	let mut s = String::new();
	s.push_str(&format!(
		"nejiloopfiles {VERSION} — expand a source tree into n output trees\n"
	));
	s.push_str("\nUSAGE:\n    nejiloopfiles --input <dir> --output <dir>\n");
	s.push_str("\nOPTIONS:\n");
	s.push_str("    -i, --input <dir>    source tree (contains nejiloopfiles.json)\n");
	s.push_str("    -o, --output <dir>   destination tree\n");
	s.push_str("    -h, --help           print this help\n");
	s.push_str("    -V, --version        print version\n");
	s.push_str("\nThe source tree is copied into the destination tree. Folders, file names\n");
	s.push_str("and file contents that carry a nejiloopfiles(X) marker are expanded once\n");
	s.push_str("per item of the variable; everything else is copied as it is. A file is\n");
	s.push_str("read as bytes and only the marker is replaced, so the encoding does not\n");
	s.push_str("matter. The destination tree is created if it does not exist, and it is\n");
	s.push_str("not cleaned: an existing file is overwritten, a file left over from\n");
	s.push_str("an older run stays as it is.\n");
	s.push_str("\nMARKERS:\n");
	for (m, d) in [
		("nejiloopfiles(X)", "the current value of X"),
		("nejiloopfiles()", "the item of the innermost loop\n                            (nejiloopfiles(lang)nejiloopfiles()\n                            test.txt -> jajatest.txt)"),
		("nejiloopfiles(...X)", "every item of X as a \"a\",\"b\" list"),
		(
			"nejiloopfiles{\"x\":\"a\"}",
			"the prefix only is removed; the body is\n                            left exactly as it is",
		),
		(
			"nejiloopfilesa",
			"nejiloopfiles (the escape, for the word\n                            \"nejiloopfiles\" itself)",
		),
	] {
		s.push_str(&format!("    {m:<24}{d}\n"));
	}
	s.push_str("\nA folder named nejiloopfiles(X) is copied once per item of X, into a\n");
	s.push_str("folder named after the item. A file named nejiloopfiles(X).txt becomes\n");
	s.push_str("ja.txt, en.txt, ... The text around the marker stays, so\n");
	s.push_str("index.nejiloopfiles(lang).html becomes index.ja.html, and a name may\n");
	s.push_str("hold more than one marker: nejiloopfiles(lang)nejiloopfiles()test.txt\n");
	s.push_str("becomes jajatest.txt. Inside a file, nejiloopfiles(lang) becomes the\n");
	s.push_str("current item; outside a loop nejiloopfiles(X) has no current\n");
	s.push_str("value: the first item of the variable is used, and nothing at\n");
	s.push_str("all if the variable has no items. Folders may be nested, so\n");
	s.push_str("nejiloopfiles(lang)/nejiloopfiles(lang2) with\n");
	s.push_str("\"lang2\": \"nejiloopfiles(...lang)\" gives the four combinations\n");
	s.push_str("ja/ja, ja/en, en/ja, en/en.\n");
	s.push_str("\nCONFIGURATION (nejiloopfiles.json in the source tree):\n");
	for (k, d) in [
		("\"X\": [\"a\",\"b\"]", "fixed items"),
		("\"X\": \"nejiloopfiles(...Y)\"", "the items of Y (an alias)"),
		(
			"\"X\": [\"nejiloopfiles(...Y)\",\"c\"]",
			"the items of Y spread into the array",
		),
		(
			"\"X\": {\"lookup\": \"path\"}",
			"the items collected from the\n                                        nejiloopfiles{\"x\":\"a\"}\n                                        assignments under path. The path\n                                        is relative to the root of the\n                                        source tree, and is used as it\n                                        is, before expansion. The\n                                        value may be an array of paths",
		),
		(
			"\"exclude\": [\"png\",\"jpg\"]",
			"a reserved key. The files with these\n                                        extensions are copied byte for byte:\n                                        the markers inside them are left\n                                        alone, and they are not read by a\n                                        lookup either. The extension is\n                                        matched without regard to upper and\n                                        lower case, and the leading dot may\n                                        be left out",
		),
	] {
		s.push_str(&format!("    {k:<33}{d}\n"));
	}
	s.push_str("\nAn assignment in a file is written as\n");
	s.push_str("nejiloopfiles{\"x\": \"a\"} and is collected by the lookup\n");
	s.push_str("of the same key. The value of a collected assignment is a string or\n");
	s.push_str("an array of strings; an object, a number and anything else is an error.\n");
	s.push_str("The assignments of the other keys are left alone. Several assignments\n");
	s.push_str("may be written on one line. The files directly under the path are read,\n");
	s.push_str("in name order, whatever their encoding is. With \"*\" the whole source\n");
	s.push_str("tree is walked; the configuration file itself is not read.\n");
	s.push_str("\nAn unknown variable, a broken configuration file or a missing lookup is an\n");
	s.push_str("error: the message goes to stderr and the exit status is 1.\n");
	s.push_str("\nEXAMPLE:\n    $ nejiloopfiles --input src --output out\n");
	s
}
fn main() {
	let mut args = std::env::args().skip(1);
	let mut input: Option<PathBuf> = None;
	let mut output: Option<PathBuf> = None;

	while let Some(a) = args.next() {
		match a.as_str() {
			"-i" | "--input" => {
				let Some(v) = args.next() else {
					fail(format!("{} needs a path", a));
				};
				input = Some(PathBuf::from(v));
			}
			"-o" | "--output" => {
				let Some(v) = args.next() else {
					fail(format!("{} needs a path", a));
				};
				output = Some(PathBuf::from(v));
			}
			"-h" | "--help" => {
				print!("{}", usage());
				return;
			}
			"-V" | "--version" => {
				println!("nejiloopfiles {}", VERSION);
				return;
			}
			_ => fail(format!("unknown argument: {} (try --help)", a)),
		}
	}

	let Some(input) = input else {
		fail("--input is required (try --help)".to_string());
	};
	let Some(output) = output else {
		fail("--output is required (try --help)".to_string());
	};

	let cfg_path = input.join("nejiloopfiles.json");
	let cfg = match fs::read_to_string(&cfg_path) {
		Ok(s) => s,
		Err(e) => fail(format!("config {}: {}", cfg_path.display(), e)),
	};

	let mut st = State {
		input: input.clone(),
		defs: HashMap::new(),
		resolved: HashMap::new(),
		visiting: Vec::new(),
		pairs: HashMap::new(),
		exclude: HashSet::new(),
	};
	for (k, v) in parse_pairs(&cfg) {
		// 予約キー "exclude" は触らない拡張子の一覧
		if k == "exclude" {
			let list = if v.starts_with('[') {
				array_items(&v)
			} else {
				vec![v.trim_matches('"').to_string()]
			};
			for e in list {
				if e.starts_with('{') || e.starts_with('[') {
					fail(format!(
						"the extension of \"exclude\" must be a string — {}",
						cfg_path.display()
					));
				}
				let e = e.trim().trim_start_matches('.').to_lowercase();
				if !e.is_empty() {
					st.exclude.insert(e);
				}
			}
			continue;
		}
		if v.starts_with('[') {
			// 配列の要素は文字列だけ
			let items = array_items(&v);
			for it in &items {
				if it.starts_with('{') || it.starts_with('[') {
					fail(format!(
						"the item of \"{}\" must be a string — {}",
						k,
						cfg_path.display()
					));
				}
			}
			st.defs.insert(k, VarDef::Array(items));
		} else if v.starts_with('{') {
			// オブジェクトは {"lookup": "path"} だけ
			let inner = v
				.trim()
				.trim_start_matches('{')
				.trim_end_matches('}')
				.to_string();
			let lookup = parse_pairs(&inner)
				.iter()
				.find(|(k, _)| k == "lookup")
				.map(|(_, v)| v.clone());
			let Some(lookup) = lookup else {
				fail(format!(
					"the value of \"{}\" must be a string, an array, or {{\"lookup\": \"path\"}} — {}",
					k,
					cfg_path.display()
				));
			};
			// lookup の値はパス（文字列）、またはパスの配列
			let dirs = if lookup.trim_start().starts_with('[') {
				let items = array_items(&lookup);
				for it in &items {
					if it.starts_with('{') || it.starts_with('[') {
						fail(format!(
							"the path of \"{}\" must be a string — {}",
							k,
							cfg_path.display()
						));
					}
				}
				items
			} else if lookup.trim_start().starts_with('{') {
				fail(format!(
					"the path of \"{}\" must be a string or an array of paths — {}",
					k,
					cfg_path.display()
				));
			} else {
				vec![lookup.trim_matches('"').to_string()]
			};
			st.defs.insert(k, VarDef::Scan(dirs));
		} else if v.starts_with('"') {
			st.defs
				.insert(k, VarDef::Alias(v.trim_matches('"').to_string()));
		} else {
			fail(format!(
				"the value of \"{}\" must be a string, an array, or {{\"lookup\": \"path\"}} — {}",
				k,
				cfg_path.display()
			));
		}
	}

	// 展開（変数は現れたときに解決される）
	if let Err(e) = fs::create_dir_all(&output) {
		fail(format!("output {}: {}", output.display(), e));
	}
	expand(&mut st, &input, &output, &[]);
}

// ---------- テスト ----------

#[cfg(test)]
mod tests {
	use super::*;

	fn pairs(obj: &str) -> Vec<(String, String)> {
		parse_pairs(obj)
	}

	#[test]
	fn quoted_string_is_read_as_a_whole() {
		let b: Vec<char> = "\"a\\\"b\"".chars().collect();
		let (val, next) = read_quoted(&b, 0).unwrap();
		assert_eq!(val, "a\\\"b");
		assert_eq!(next, b.len());
	}

	#[test]
	fn object_end_ignores_braces_inside_strings() {
		let b: Vec<char> = "{\"a\": \"}\", \"b\": \"{\"}".chars().collect();
		assert_eq!(find_object_end(&b, 0), Some(b.len() - 1));
	}

	#[test]
	fn object_end_ignores_escaped_quotes() {
		let b: Vec<char> = "{\"a\": \"\\\"}\"}".chars().collect();
		assert_eq!(find_object_end(&b, 0), Some(b.len() - 1));
	}

	#[test]
	fn pairs_read_json_style_keys_and_values() {
		let got = pairs("{\"tagslug\": \"a\", \"n\": [\"x\", \"y\"], \"o\": {\"k\": \"v\"}}");
		assert_eq!(got[0], ("tagslug".to_string(), "\"a\"".to_string()));
		assert_eq!(got[1], ("n".to_string(), "[\"x\", \"y\"]".to_string()));
		assert_eq!(got[2], ("o".to_string(), "{\"k\": \"v\"}".to_string()));
	}

	#[test]
	fn single_quoted_keys_are_not_json_and_not_read() {
		let got = pairs("{tagslug: \"a\"}");
		assert!(got.is_empty());
	}

	#[test]
	fn array_items_keep_commas_inside_strings() {
		assert_eq!(
			array_items("[\"a,b\", \"c\"]"),
			vec!["a,b".to_string(), "c".to_string()]
		);
	}

	#[test]
	fn comments_are_stripped_but_strings_are_kept() {
		let mut in_block = false;
		assert_eq!(
			strip_comments("var x = 1; // nejiloopfiles{\"a\": \"b\"}", &mut in_block),
			"var x = 1; "
		);
		assert_eq!(
			strip_comments("var u = \"https://x/y\";", &mut in_block),
			"var u = \"https://x/y\";"
		);
		assert_eq!(
			strip_comments("/* a */ var v = 1;", &mut in_block),
			" var v = 1;"
		);
		// 複数行にまたがるブロックコメント
		assert_eq!(strip_comments("/* open", &mut in_block), "");
		assert!(in_block);
		assert_eq!(
			strip_comments("still comment */ var w = 2;", &mut in_block),
			" var w = 2;"
		);
		assert!(!in_block);
	}

	#[test]
	fn marker_objects_are_extracted_with_their_body() {
		let got = nejiloop_objects("x = nejiloopfiles{ \"a\": \"}\" };");
		assert_eq!(got, vec!["{ \"a\": \"}\" }".to_string()]);
	}

	#[test]
	fn an_object_value_is_not_allowed_in_an_assignment() {
		// 代入の値は文字列か配列だけ。オブジェクトはエラー
		let v = parse_pairs("{ \"x\": {\"k\":\"v\"} }");
		assert_eq!(v.len(), 1);
		assert!(assignment_value_error(&v[0].0, &v[0].1, "a.txt").is_some());
		// 文字列と配列は問題ない
		let v = parse_pairs("{ \"x\": \"one\" }");
		assert!(assignment_value_error(&v[0].0, &v[0].1, "a.txt").is_none());
		let v = parse_pairs("{ \"x\": [\"one\",\"two\"] }");
		assert!(assignment_value_error(&v[0].0, &v[0].1, "a.txt").is_none());
	}

	#[test]
	fn several_markers_in_one_line_are_all_extracted() {
		let got = nejiloop_objects(
			"nejiloopfiles{ \"x\": \"one\" }, nejiloopfiles{ \"x\": \"two\" }",
		);
		assert_eq!(
			got,
			vec![
				"{ \"x\": \"one\" }".to_string(),
				"{ \"x\": \"two\" }".to_string()
			]
		);
	}

	#[test]
	fn transform_removes_the_prefix_only() {
		let mut resolved = HashMap::new();
		resolved.insert("lang".to_string(), vec!["ja".to_string(), "en".to_string()]);
		let stack = vec![("lang".to_string(), "ja".to_string())];
		let got = transform(
			b"const user = nejiloopfiles{ \"a\": \"b } c\" };",
			&resolved,
			&stack,
		);
		assert_eq!(got, b"const user = { \"a\": \"b } c\" };");
	}

	#[test]
	fn transform_expands_variables_and_lists() {
		let mut resolved = HashMap::new();
		resolved.insert("lang".to_string(), vec!["ja".to_string(), "en".to_string()]);
		let stack = vec![("lang".to_string(), "ja".to_string())];
		assert_eq!(transform(b"nejiloopfiles(lang)", &resolved, &stack), b"ja");
		// Spread 形は引用符の外側だけが外れ、文字列の中に溶ける
		assert_eq!(
			transform(b"nejiloopfiles(...lang)", &resolved, &stack),
			b"ja\",\"en"
		);
		assert_eq!(
			transform(b"\"nejiloopfiles(...lang)\"", &resolved, &stack),
			b"\"ja\",\"en\""
		);
		assert_eq!(transform(b"nejiloopfiles()", &resolved, &stack), b"ja");
		assert_eq!(
			transform(b"nejiloopfilesa", &resolved, &stack),
			b"nejiloopfiles"
		);
	}

	fn state_with(defs: Vec<(&str, VarDef)>) -> State {
		let mut defs_map = HashMap::new();
		for (k, v) in defs {
			defs_map.insert(k.to_string(), v);
		}
		State {
			input: PathBuf::from("."),
			defs: defs_map,
			resolved: HashMap::new(),
			visiting: Vec::new(),
			pairs: HashMap::new(),
			exclude: HashSet::new(),
		}
	}

	#[test]
	fn marker_string_is_a_reference_to_a_variable() {
		assert_eq!(marker_var("nejiloopfiles(lang)"), Some("lang".to_string()));
		assert_eq!(marker_var("lang"), None);
		assert_eq!(marker_var("nejiloopfiles()"), None);
		// Spread 形は単一形とは別
		assert_eq!(marker_var("nejiloopfiles(...lang)"), Some("...lang".to_string()));
		assert_eq!(marker_var_spread("nejiloopfiles(...lang)"), Some("lang".to_string()));
		assert_eq!(marker_var_spread("nejiloopfiles(lang)"), None);
	}

	#[test]
	fn alias_of_a_spread_marker_takes_the_items_of_that_variable() {
		let mut st = state_with(vec![
			("lang", VarDef::Array(vec!["ja".to_string(), "en".to_string()])),
			("lang2", VarDef::Alias("nejiloopfiles(...lang)".to_string())),
		]);
		assert_eq!(resolve(&mut st, "lang2"), vec!["ja".to_string(), "en".to_string()]);
	}

	#[test]
	fn a_single_marker_as_an_alias_is_not_supported() {
		assert_eq!(classify_ref("nejiloopfiles(lang)"), RefKind::Unsupported);
		assert_eq!(
			classify_ref("nejiloopfiles(...lang)"),
			RefKind::Spread("lang".to_string())
		);
		assert_eq!(classify_ref("lang"), RefKind::Literal);
	}

	#[test]
	fn plain_string_is_a_literal_even_when_a_variable_of_that_name_exists() {
		let mut st = state_with(vec![
			("lang", VarDef::Array(vec!["ja".to_string(), "en".to_string()])),
			("lang2", VarDef::Alias("lang".to_string())),
		]);
		assert_eq!(resolve(&mut st, "lang2"), vec!["lang".to_string()]);
	}

	#[test]
	fn array_elements_that_are_spread_markers_are_spread() {
		let mut st = state_with(vec![
			("lang", VarDef::Array(vec!["ja".to_string(), "en".to_string()])),
			(
				"hoge",
				VarDef::Array(vec![
					"nejiloopfiles(...lang)".to_string(),
					"self-intro".to_string(),
				]),
			),
		]);
		assert_eq!(
			resolve(&mut st, "hoge"),
			vec!["ja".to_string(), "en".to_string(), "self-intro".to_string()]
		);
	}

	#[test]
	fn a_single_marker_in_an_array_is_not_supported() {
		assert_eq!(classify_ref("nejiloopfiles(lang)"), RefKind::Unsupported);
		assert_eq!(
			classify_ref("nejiloopfiles(...lang)"),
			RefKind::Spread("lang".to_string())
		);
		assert_eq!(classify_ref("self-intro"), RefKind::Literal);
	}

	#[test]
	fn file_name_markers_are_parsed() {
		// マーカーは名前のどこにあってもよい
		let parts = parse_name("nejiloopfiles(lang).txt");
		assert_eq!(parts.len(), 2);
		assert!(matches!(&parts[0], NamePart::Marker(v) if v == "lang"));
		assert!(matches!(&parts[1], NamePart::Text(t) if t == ".txt"));
		// 名前の中のマーカーは 1 つに限らない
		let parts = parse_name("nejiloopfiles(lang)nejiloopfiles()test.txt");
		assert_eq!(parts.len(), 3);
		assert!(matches!(&parts[0], NamePart::Marker(v) if v == "lang"));
		assert!(matches!(&parts[1], NamePart::Marker(v) if v.is_empty()));
		assert!(matches!(&parts[2], NamePart::Text(t) if t == "test.txt"));
		// マーカーのない名前
		let parts = parse_name("plain.txt");
		assert_eq!(parts.len(), 1);
		assert!(matches!(&parts[0], NamePart::Text(t) if t == "plain.txt"));
	}

	#[test]
	fn a_name_with_markers_is_expanded() {
		let mut resolved = HashMap::new();
		resolved.insert("lang".to_string(), vec!["ja".to_string(), "en".to_string()]);
		let stack = vec![("lang".to_string(), "ja".to_string())];
		let parts = parse_name("nejiloopfiles(lang)nejiloopfiles()test.txt");
		assert_eq!(
			expand_name(&parts, "lang", "ja", &stack, &resolved),
			"jajatest.txt"
		);
		let parts = parse_name("index.nejiloopfiles(lang).html");
		assert_eq!(
			expand_name(&parts, "lang", "ja", &stack, &resolved),
			"index.ja.html"
		);
	}
}
