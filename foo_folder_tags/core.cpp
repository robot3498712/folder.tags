#include "core.h"
#include <windows.h>
#include <algorithm>
#include <set>
#include <stdexcept>

namespace ft {
using namespace std;

wstring wide(string_view s) {
	if (s.empty()) return {};
	if (s.size() > INT_MAX) throw runtime_error("input too large");
	int n = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, s.data(), int(s.size()), nullptr, 0);
	if (!n) throw runtime_error("invalid UTF-8");
	wstring out(n, 0);
	MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, s.data(), int(s.size()), out.data(), n);
	return out;
}

string utf8(wstring_view s) {
	if (s.empty()) return {};
	if (s.size() > INT_MAX) throw runtime_error("input too large");
	int n = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, s.data(), int(s.size()), nullptr, 0, nullptr, nullptr);
	if (!n) throw runtime_error("invalid Unicode surrogate");
	string out(n, 0);
	WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, s.data(), int(s.size()), out.data(), n, nullptr, nullptr);
	return out;
}

namespace {
struct Parser {
	wstring input;
	size_t pos = 0;

	[[noreturn]] void fail(const char* why) const {
		throw runtime_error(string(why) + " at character " + to_string(pos + 1));
	}
	wchar_t next() {
		if (pos == input.size()) fail("unexpected end");
		return input[pos++];
	}
	void space() {
		while (pos < input.size() && wstring_view(L" \t\r\n").find(input[pos]) != wstring::npos) ++pos;
	}
	bool take(wchar_t c) {
		space();
		if (pos == input.size() || input[pos] != c) return false;
		++pos;
		return true;
	}
	wchar_t escape() {
		wchar_t c = next();
		auto i = wstring_view(L"\"\\/bfnrt").find(c);
		if (i != wstring::npos) return L"\"\\/\b\f\n\r\t"[i];
		if (c != 'u') fail("bad escape");
		unsigned code = 0;
		for (int j = 0; j < 4; ++j) {
			c = next();
			auto digit = wstring_view(L"0123456789abcdefABCDEF").find(c);
			if (digit == wstring::npos) fail("bad Unicode escape");
			code = code * 16 + unsigned(digit > 15 ? digit - 6 : digit);
		}
		return wchar_t(code);
	}
	string quoted() {
		if (!take('"')) fail("expected string");
		wstring s;
		for (;;) {
			auto c = next();
			if (c == '"') return utf8(s);
			if (c < 32) fail("unescaped control character");
			s += c == '\\' ? escape() : c;
		}
	}
	Json value(unsigned depth = 0) {
		if (depth > 32) fail("nesting too deep");
		Json v{};
		if (take('[')) {
			v.type = '[';
			if (!take(']')) {
				do { v.array.push_back(value(depth + 1)); } while (take(','));
				if (!take(']')) fail("expected ]");
			}
		} else if (take('{')) {
			v.type = '{';
			if (!take('}')) {
				do {
					auto key = quoted();
					if (!take(':')) fail("expected :");
					if (!v.object.emplace(key, value(depth + 1)).second) fail("duplicate name");
				} while (take(','));
				if (!take('}')) fail("expected }");
			}
		} else {
			v.type = '"';
			v.text = quoted();
		}
		return v;
	}
};

string trim(string_view text) {
	constexpr wstring_view ws = L" \t\n\v\f\r\u0085\u00A0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200A\u2028\u2029\u202F\u205F\u3000";
	auto s = wide(text);
	auto a = s.find_first_not_of(ws);
	return a == wstring::npos ? "" : utf8(wstring_view(s).substr(a, s.find_last_not_of(ws) - a + 1));
}

string upper(string_view text) {
	auto s = wide(text);
	if (s.empty()) return {};
	int n = LCMapStringEx(LOCALE_NAME_INVARIANT, LCMAP_UPPERCASE, s.data(), int(s.size()), nullptr, 0, nullptr, nullptr, 0);
	wstring out(n, 0);
	if (!n || !LCMapStringEx(LOCALE_NAME_INVARIANT, LCMAP_UPPERCASE, s.data(), int(s.size()), out.data(), n, nullptr, nullptr, 0))
		throw runtime_error("cannot uppercase name");
	return utf8(out);
}

string clean(string_view path) {
	if (path.starts_with('/')) return {};
	string out;
	while (!path.empty()) {
		auto end = path.find('/');
		auto part = path.substr(0, end);
		if (part == "..") {
			if (out.empty()) return {};
			auto slash = out.rfind('/');
			out.resize(slash == string::npos ? 0 : slash);
		} else if (!part.empty() && part != ".") {
			if (!out.empty()) out += '/';
			out += part;
		}
		if (end == string::npos) break;
		path.remove_prefix(end + 1);
	}
	return out;
}
}

Json json(string_view bytes) {
	if (bytes.starts_with("\xEF\xBB\xBF")) bytes.remove_prefix(3);
	Parser parser{wide(bytes)};
	auto root = parser.value();
	parser.space();
	if (parser.pos != parser.input.size()) parser.fail("trailing data");
	return root;
}

string normalize(string_view key) {
	static const map<string,string> aliases = {
		{"TALB","ALBUM"},{"©ALB","ALBUM"},{"TAL","ALBUM"},
		{"ALBUM ARTIST","ALBUMARTIST"},{"ALBUM_ARTIST","ALBUMARTIST"},{"TPE2","ALBUMARTIST"},{"AART","ALBUMARTIST"},{"TP2","ALBUMARTIST"},
		{"TPE1","ARTIST"},{"©ART","ARTIST"},{"TP1","ARTIST"},
		{"YEAR","DATE"},{"RELEASEDATE","DATE"},{"TDRC","DATE"},{"TYER","DATE"},{"TDAT","DATE"},{"©DAY","DATE"},{"TYE","DATE"},
		{"ORIGINAL_DATE","ORIGINALDATE"},{"ORIGINAL_YEAR","ORIGINALDATE"},{"ORIGINAL DATE","ORIGINALDATE"},
		{"DISC","DISCNUMBER"},{"DISK","DISCNUMBER"},{"DISC_NUMBER","DISCNUMBER"},{"TPOS","DISCNUMBER"},
		{"DISC_SUBTITLE","DISCSUBTITLE"},{"SETSUBTITLE","DISCSUBTITLE"},
		{"TCON","GENRE"},{"©GEN","GENRE"},{"TCO","GENRE"},
		{"RELEASE_TYPE","RELEASETYPE"},{"TIT2","TITLE"},{"©NAM","TITLE"},{"TT2","TITLE"},
		{"TRACK","TRACKNUMBER"},{"TRACKNUM","TRACKNUMBER"},{"TRACK_NUMBER","TRACKNUMBER"},
		{"TRCK","TRACKNUMBER"},{"TRKN","TRACKNUMBER"},{"TRK","TRACKNUMBER"},
		{"ALBUM ARTISTS","ALBUMARTISTS"},{"ALBUM_ARTISTS","ALBUMARTISTS"},
		{"TRACKTOTAL","TOTALTRACKS"},{"DISCTOTAL","TOTALDISCS"}
	};
	auto name = upper(trim(key));
	auto it = aliases.find(name);
	return it == aliases.end() ? name : it->second;
}

File parse(string_view bytes) {
	auto root = json(bytes);
	if (root.type != '[') throw runtime_error("expected an array of entries");
	File file;
	for (const auto& item : root.array) {
		string prefix = "entry " + to_string(file.size() + 1) + ": ";
		if (item.type != '{') throw runtime_error(prefix + "expected object");
		Entry entry;
		set<string> seen;
		for (auto& [key, val] : item.object) {
			Values values;
			auto add = [&](const Json& s) {
				if (s.type != '"') throw runtime_error(prefix + key + " requires text");
				auto v = trim(s.text);
				if (!v.empty()) values.push_back(move(v));
			};
			if (val.type == '[') for (auto& s : val.array) add(s);
			else add(val);
			if (key == "@") {
				if (values.size() != 1 || (entry.target = clean(values.front())).empty())
					throw runtime_error(prefix + "invalid @ path");
			} else {
				auto name = normalize(key);
				if (!seen.insert(name).second) throw runtime_error(prefix + "duplicate " + name);
				if (!name.starts_with('@')) entry.tags.emplace(name, move(values));
			}
		}
		file.push_back(move(entry));
	}
	return file;
}

static Values keywords(const Values& input) {
	Values out;
	set<string> seen;
	for (string_view s : input) {
		for (;;) {
			auto comma = s.find(',');
			auto word = trim(s.substr(0, comma));
			if (!word.empty() && seen.insert(upper(word)).second) out.push_back(move(word));
			if (comma == string::npos) break;
			s.remove_prefix(comma + 1);
		}
	}
	return out;
}

static void applyEntry(Tags& out, const Tags& tags) {
	auto remove = [&](const string& key) {
		if (!tags.contains(key)) out[key].clear();
	};
	if (tags.contains("GENRE")) remove("GENRES");
	if (tags.contains("DATE")) remove("ORIGINALDATE");
	for (const string role : {"ARTIST","ALBUMARTIST","COMPOSER","REMIXER","LYRICIST","CONDUCTOR","PRODUCER","ARRANGER"}) {
		if (tags.contains(role)) {
			remove(role + "S");
			remove(role + "_CREDIT");
		}
		if (tags.contains(role) || tags.contains(role + "S")) {
			remove(role + "S_CREDIT");
			remove("MUSICBRAINZ_" + role + "ID");
		}
	}
	for (auto& [key, values] : tags) {
		auto& dest = out[key];
		dest = key == "KEYWORDS" ? keywords(values) : values;
		if (key != "TRACKNUMBER" && key != "DISCNUMBER") continue;
		string total = key == "TRACKNUMBER" ? "TOTALTRACKS" : "TOTALDISCS";
		for (auto& s : dest) {
			auto slash = s.find('/');
			if (slash == 0 || slash == string::npos || slash + 1 == s.size() ||
				s.find('/', slash + 1) != string::npos || s.find_first_not_of("0123456789/") != string::npos) continue;
			if (!tags.contains(total)) out[total] = {s.substr(slash + 1)};
			s.resize(slash);
		}
	}
}

Changes merge(const vector<Layer>& layers) {
	Changes result;
	for (bool tracks : {false,true}) {
		for (size_t i = 0; i < layers.size(); ++i) {
			for (auto& entry : *layers[i].file) {
				if (entry.tags.empty() || tracks != !entry.target.empty()) continue;
				if (tracks && entry.target != layers[i].relative) continue;
				applyEntry(result.tags, entry.tags);
				if (result.nearest == string::npos || i > result.nearest) result.nearest = i;
			}
		}
	}
	return result;
}
}
