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
use std::collections::HashMap;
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

fn nejiloop_object(line: &str) -> Option<String> {
	let i = line.find("nejiloopfiles{")?;
	let start = i + "nejiloopfiles".len();
	let b: Vec<char> = line.chars().collect();
	let start_char = line[..start].chars().count();
	let end_char = find_object_end(&b, start_char)?;
	Some(b[start_char..=end_char].iter().collect())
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
		}
		i += 1;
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

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
	for e in fs::read_dir(dir).unwrap().filter_map(|e| e.ok()) {
		let p = e.path();
		let name = p.file_name().unwrap().to_string_lossy().to_string();
		if name.starts_with('_') || name.starts_with('.') {
			continue;
		}
		if p.is_dir() {
			collect_files(&p, out);
		} else {
			out.push(p);
		}
	}
}

fn parse_marker(name: &str) -> Option<(String, String)> {
	let inner = name.strip_prefix("nejiloopfiles(")?;
	let (loopname, tail) = inner.split_once(')')?;
	Some((loopname.to_string(), tail.to_string()))
}

fn scan_file(st: &mut State, p: &Path, varname: &str, items: &mut Vec<String>) {
	let cached = st.pairs.get(p).cloned();
	let pairs = match cached {
		Some(v) => v,
		None => {
			let src = match fs::read(p) {
				Ok(bytes) => String::from_utf8(bytes).unwrap_or_default(),
				Err(e) => fail(format!("{}: {}", p.display(), e)),
			};
			let mut pairs: Vec<(String, String)> = Vec::new();
			let mut in_block = false;
			for line in src.lines() {
				// コメント（// … と /* … */）は集計しない。文字列内の //
				// や波括弧はコメント扱いにしない。
				let code = strip_comments(line, &mut in_block);
				if let Some(obj) = nejiloop_object(&code) {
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
			collect_value(v, items);
		}
	}
}

// lookup のパスはファイルでもディレクトリでもよい
fn scan_path(st: &mut State, p: &Path, varname: &str, items: &mut Vec<String>) {
	if p.is_dir() {
		scan_dir(st, p, varname, items);
	} else {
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
	content: &str,
	resolved: &HashMap<String, Vec<String>>,
	stack: &[(String, String)],
) -> String {
	let mut out = String::new();
	let mut i = 0;
	while i < content.len() {
		if content[i..].starts_with("nejiloopfiles(") {
			let start = i + "nejiloopfiles(".len();
			let Some(rel) = content[start..].find(')') else {
				out.push_str(&content[i..]);
				break;
			};
			let varname = content[start..start + rel].trim().to_string();
			if varname.is_empty() {
				match stack.last() {
					Some((_, item)) => {
						out.push_str(item);
						i = start + rel + 1;
					}
					None => fail(format!(
						"nejiloopfiles(): no loop context — {}",
						content.lines().next().unwrap_or("")
					)),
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
					list[1..list.len() - 1].to_string()
				} else {
					String::new()
				};
				out.push_str(&list);
				i = start + rel + 1;
			} else {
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
				out.push_str(&current);
				i = start + rel + 1;
			}
		} else if content[i..].starts_with("nejiloopfiles{") {
			// 変数代入として出力（接頭辞だけを消す。中身はそのまま）
			let start = i + "nejiloopfiles".len();
			let Some(rel) = content[start..].find('}') else {
				out.push_str(&content[i..]);
				break;
			};
			out.push_str(&content[start..start + rel + 1]);
			i = start + rel + 1;
		} else if content[i..].starts_with("nejiloopfilesa") {
			out.push_str("nejiloopfiles");
			i += "nejiloopfilesa".len();
		} else {
			let l = content[i..].chars().next().unwrap().len_utf8();
			out.push_str(&content[i..i + l]);
			i += l;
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
		let Some((loopname, tail)) = parse_marker(&name) else {
			// マーカーのないフォルダ/ファイル
			if fs::metadata(&entry).unwrap().is_dir() {
				expand(st, &entry, &out.join(&name), stack);
			} else {
				// テキストファイルだけ変換する。UTF-8 でなければそのまま写す
				let bytes = match fs::read(&entry) {
					Ok(b) => b,
					Err(e) => fail(format!("{}: {}", entry.display(), e)),
				};
				let dst = out.join(&name);
				mkdir_parent(&dst);
				match String::from_utf8(bytes) {
					Ok(content) => {
						let body = transform(&content, &st.resolved, stack);
						fs::write(&dst, body).unwrap();
					}
					Err(e) => {
						fs::write(&dst, e.into_bytes()).unwrap();
					}
				}
			}
			continue;
		};
		let meta = fs::metadata(&entry).unwrap();
		if meta.is_dir() {
			// ループフォルダ: アイテムぶんサブツリーを展開する
			for item in resolve(st, &loopname) {
				let mut sub_stack: Vec<(String, String)> = stack.to_vec();
				sub_stack.push((loopname.clone(), item.clone()));
				let item_out = out.join(&item);
				// ループフォルダ自身の中身を展開する（親フォルダではなく）
				expand(st, &entry, &item_out, &sub_stack);
			}
		} else {
			// ループファイル: アイテムぶん出力（置られた場所に <アイテム><尾>）
			// テキストファイルだけ変換する。UTF-8 でなければそのまま写す
			let bytes = match fs::read(&entry) {
				Ok(b) => b,
				Err(e) => fail(format!("{}: {}", entry.display(), e)),
			};
			for item in resolve(st, &loopname) {
				let mut sub_stack: Vec<(String, String)> = stack.to_vec();
				sub_stack.push((loopname.clone(), item.clone()));
				let dst = out.join(format!("{}{}", item, tail));
				mkdir_parent(&dst);
				match String::from_utf8(bytes.clone()) {
					Ok(content) => {
						let body = transform(&content, &st.resolved, &sub_stack);
						fs::write(&dst, body).unwrap();
					}
					Err(e) => {
						fs::write(&dst, e.into_bytes()).unwrap();
					}
				}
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
	s.push_str("per item of the variable; everything else is copied as it is. Files that\n");
	s.push_str("are not UTF-8 are copied as they are. The destination tree is created\n");
	s.push_str("if it does not exist, and it is not cleaned: an existing file is\n");
	s.push_str("overwritten, a file left over from an older run stays as it is.\n");
	s.push_str("\nMARKERS:\n");
	for (m, d) in [
		("nejiloopfiles(X)", "the current value of X"),
		("nejiloopfiles()", "the item of the innermost loop"),
		("nejiloopfiles(...X)", "every item of X as a \"a\",\"b\" list"),
		(
			"nejiloopfiles{\"x\":1}",
			"the prefix only is removed; the body is\n                            left exactly as it is",
		),
		(
			"nejiloopfilesa",
			"nejiloopfiles (the escape, for the word\n                            \"nejiloopfiles\" itself)",
		),
	] {
		s.push_str(&format!("    {m:<22}{d}\n"));
	}
	s.push_str("\nA folder named nejiloopfiles(X) is copied once per item of X, into a\n");
	s.push_str("folder named after the item. A file named nejiloopfiles(X).txt becomes\n");
	s.push_str("ja.txt, en.txt, ... The text around the marker stays, so\n");
	s.push_str("index.nejiloopfiles(lang).html becomes index.ja.html. Inside a file,\n");
	s.push_str("nejiloopfiles(lang) becomes the current item. Folders may be nested, so\n");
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
			"the items collected from the\n                                        nejiloopfiles{\"x\":1}\n                                        assignments under path. The path\n                                        is relative to the root of the\n                                        source tree, and is used as it\n                                        is, before the expansion",
		),
	] {
		s.push_str(&format!("    {k:<33}{d}\n"));
	}
	s.push_str("\nAn assignment in a file is written as\n");
	s.push_str("nejiloopfiles{\"x\": \"a\"} and is collected by the lookup\n");
	s.push_str("of the same key. The files directly under the path are read, in name\n");
	s.push_str("order.\n");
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
	};
	for (k, v) in parse_pairs(&cfg) {
		if v.starts_with('[') {
			st.defs.insert(k, VarDef::Array(array_items(&v)));
		} else if v.starts_with('{') {
			let inner = v
				.trim()
				.trim_start_matches('{')
				.trim_end_matches('}')
				.to_string();
			let dirs = parse_pairs(&inner)
				.iter()
				.find(|(k, _)| k == "lookup")
				.map(|(_, v)| v.trim_matches('"').to_string())
				.unwrap_or_default();
			st.defs.insert(k, VarDef::Scan(vec![dirs]));
		} else {
			st.defs
				.insert(k, VarDef::Alias(v.trim_matches('"').to_string()));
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
	fn marker_object_is_extracted_with_its_body() {
		let got = nejiloop_object("x = nejiloopfiles{ \"a\": \"}\" };").unwrap();
		assert_eq!(got, "{ \"a\": \"}\" }");
	}

	#[test]
	fn transform_removes_the_prefix_only() {
		let mut resolved = HashMap::new();
		resolved.insert("lang".to_string(), vec!["ja".to_string(), "en".to_string()]);
		let stack = vec![("lang".to_string(), "ja".to_string())];
		let got = transform(
			"const user = nejiloopfiles{ \"a\": \"b } c\" };",
			&resolved,
			&stack,
		);
		assert_eq!(got, "const user = { \"a\": \"b } c\" };");
	}

	#[test]
	fn transform_expands_variables_and_lists() {
		let mut resolved = HashMap::new();
		resolved.insert("lang".to_string(), vec!["ja".to_string(), "en".to_string()]);
		let stack = vec![("lang".to_string(), "ja".to_string())];
		assert_eq!(transform("nejiloopfiles(lang)", &resolved, &stack), "ja");
		// Spread 形は引用符の外側だけが外れ、文字列の中に溶ける
		assert_eq!(
			transform("nejiloopfiles(...lang)", &resolved, &stack),
			"ja\",\"en"
		);
		assert_eq!(
			transform("\"nejiloopfiles(...lang)\"", &resolved, &stack),
			"\"ja\",\"en\""
		);
		assert_eq!(transform("nejiloopfiles()", &resolved, &stack), "ja");
		assert_eq!(
			transform("nejiloopfilesa", &resolved, &stack),
			"nejiloopfiles"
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
		assert_eq!(
			parse_marker("nejiloopfiles(lang).txt"),
			Some(("lang".to_string(), ".txt".to_string()))
		);
		assert_eq!(parse_marker("plain.txt"), None);
	}
}
