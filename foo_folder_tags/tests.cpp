#include "sidecars.h"
#include <filesystem>
#include <fstream>
#include <iostream>
#include <stdexcept>
using namespace ft;
using namespace std;

static void check(bool ok, const string& name) {
	if (!ok) throw runtime_error(name);
}
static void reject(string_view source, const string& name) {
	try { parse(source); }
	catch (const runtime_error&) { return; }
	throw runtime_error("accepted " + name);
}
static void shared(const Json& item) {
	auto& c = item.object;
	auto& name = c.at("name").text;
	auto& source = c.at("file").text;
	if (!c.contains("folder")) return reject(source, name);

	map<string,Tags> actual, expected;
	actual[""] = {};
	for (auto& e : parse(source)) {
		auto& group = actual[e.target];
		for (auto& [k,v] : e.tags) group[k] = v;
	}
	auto read = [&](const string& target, const Json& obj) {
		auto& group = expected[target];
		for (auto& [k,v] : obj.object) {
			auto& values = group[k];
			for (auto& s : v.array) values.push_back(s.text);
		}
	};
	read("", c.at("folder"));
	for (auto& [target,obj] : c.at("tracks").object) read(target, obj);
	check(actual == expected, name);
}

static void pathsAndCache() {
	auto drive = native("file://C:/Music/Album/CD1/a.flac");
	check(folders(drive,"Album/CD1/a.flac") == vector<wstring>{LR"(C:\Music\Album\CD1)",LR"(C:\Music\Album)"}, "library root");
	check(folders(drive,{}).size() == 3 && folders(drive,"a.flac").empty(), "drive root");
	auto unc = native(R"(file://\\server\share\disc\a.flac)");
	check(folders(unc,{}) == vector<wstring>{LR"(\\server\share\disc)"}, "share root");
	check(native("file://" + utf8(extended(unc.name))).name == unc.name, "long UNC");
	check(native("file://" + utf8(extended(drive.name))).name == drive.name, "long drive");
	check(!native("unpack://zip|file://C:/a").root && !native("https://example.org/a").root, "non-native");

	namespace fs = std::filesystem;
	auto dir = fs::absolute(fs::path("build") / ("test-" + to_string(GetCurrentProcessId())));
	check(fs::create_directory(dir), "create scratch folder");
	Cache cache;
	int reports = 0;
	auto get = [&] { return cache.get(dir.native(), [&](auto&) { ++reports; }, [] {}); };
	auto path = dir / "folder.tags";
	WIN32_FIND_DATAW data{};
	ofstream(dir / "Folder.tags") << "[]";
	check(!get(), "case-sensitive filename");
	fs::remove(dir / "Folder.tags");
	ofstream(path) << "[";
	check(!get() && probe(path.native(),data), "fresh write check bypasses negative cache");
	cache.clear();
	check(!get() && reports == 1, "broken sidecar");
	cache.clear();
	check(!get() && reports == 1, "report once per version");
	ofstream(path) << R"([{"TITLE":"test"}])";
	cache.clear();
	auto parsed = get();
	check(parsed && parsed == get(), "cached file");
	fs::remove(path);
	cache.clear();
	check(!get(), "deleted file");
	fs::remove(dir);
}

static void extra() {
	auto a = parse(R"([{"ALBUM":"outer","YEAR":"1970","GENRES":"old","ORIGINAL_DATE":"x"},
		{"@":"CD/a","TITLE":"outer track","GENRE":"live","LABEL":"A"}])");
	auto b = parse(R"([{"ALBUM":"near","TITLE":"folder","DATE":"","GENRE":"pop","ARTIST":"new","ARTISTS":"keep"},
		{"@":"a","LABEL":"B","TRACK":"3/12","DISK":"1/2","KEYWORDS":[" Dub ,Space rock,","dub, jazz "]}])");
	auto m = merge({{&a,"CD/a"},{&b,"a"}});
	auto& t = m.tags;
	check(m.nearest == 1 && t.at("ALBUM") == Values{"near"}, "nearest folder");
	check(t.at("TITLE") == Values{"outer track"} && t.at("LABEL") == Values{"B"}, "track priority");
	check(t.at("DATE").empty() && t.at("ORIGINALDATE").empty() && t.at("GENRES").empty(), "clearing");
	check(t.at("ARTISTS") == Values{"keep"} && t.at("MUSICBRAINZ_ARTISTID").empty(), "contradictions");
	check(t.at("TRACKNUMBER") == Values{"3"} && t.at("TOTALTRACKS") == Values{"12"} &&
		t.at("DISCNUMBER") == Values{"1"} && t.at("TOTALDISCS") == Values{"2"}, "numbers");
	check(t.at("KEYWORDS") == Values{"Dub","Space rock","jazz"}, "keywords");
	check(!merge({{&a,"CD/A"}}).tags.contains("TITLE"), "exact path");
	auto u = parse(R"([{"@future":"ignore","TIT2":"\uD83C\uDFB5"}])");
	check(u.front().tags == Tags{{"TITLE",{"🎵"}}}, "Unicode and reserved keys");
	for (auto s : {"[", "[{", "[{\"a\":", "[{\"a\":\"\n\"}]", R"([{"x":"\uD800"}])", R"([{"x":"\uDC00"}])",
		R"([{"x":"\u12z4"}])", R"([{"x":"\q"}])", "[{\"a\":\"\xc0\x80\"}]", R"([{"x":"a","x":"b"}])",
		R"([{"@":"a/../../b"}])", R"([{"ALBUM ARTIST":"a","TPE2":"b"}])"}) reject(s, "malformed input");
	reject(string(10000,'['), "deep input");
	reject(string("[]\0",3), "trailing NUL");
}

int main(int argc, char** argv) try {
	check(argc == 2, "expected cases.json path");
	ifstream input(argv[1], ios::binary);
	check(bool(input), "cannot open cases.json");
	auto cases = json(string(istreambuf_iterator<char>(input), {}));
	check(!cases.array.empty(), "empty corpus");
	for (auto& c : cases.array) shared(c);
	extra();
	pathsAndCache();
	cout << sizeof(void*) * 8 << "-bit: " << cases.array.size() << " shared cases and additional tests passed\n";
	return 0;
} catch (const exception& e) {
	cerr << e.what() << '\n';
	return 1;
}
