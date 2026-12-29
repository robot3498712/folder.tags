#include "sdk/foobar2000/SDK/foobar2000.h"
#include "sidecars.h"
#include <set>

DECLARE_COMPONENT_VERSION("folder.tags", "0.1.0", "Reads folder.tags overrides and protects covered audio files from tag edits.")
VALIDATE_COMPONENT_FILENAME("foo_folder_tags.dll")

namespace {
using namespace std;
constexpr GUID filterId = {0x5842eefd,0x777a,0x4ec3,{0x9b,0xbe,0xd3,0x6b,0x5c,0xd5,0x47,0x78}};
constexpr GUID branchId = {0xc040e92f,0xb75b,0x4360,{0x80,0x90,0x55,0x5e,0x1f,0xea,0x00,0x8b}};
constexpr GUID editorId = {0xc13aba5d,0x72e8,0x4a0a,{0x9a,0xb0,0x37,0x21,0xb6,0xf4,0x7e,0x9a}};
constexpr GUID menuId = {0xd7974a45,0xbf70,0x4cb9,{0xba,0x6e,0xe1,0x45,0x86,0xad,0xae,0x01}};
constexpr GUID commands[] = {
	{0x42aecadf,0xa4d0,0x4250,{0xb1,0x0c,0x1f,0xa6,0xfa,0x7e,0x68,0xa5}},
	{0x39f6daa3,0xc256,0x4a94,{0xa5,0x2a,0xc6,0xa7,0x9d,0xf1,0x18,0xd3}}
};
advconfig_branch_factory branch("folder.tags", branchId, advconfig_entry::guid_branch_tools, 0);
advconfig_string_factory editor("Path to foldertags-gui.exe", editorId, branchId, 0, "");
contextmenu_group_popup_factory group(menuId, contextmenu_groups::root, "folder.tags");
ft::Cache cache;
constexpr auto marker = "folder.tags";

void report(const string& message) {
	FB2K_console_formatter() << "folder.tags: " << message.c_str();
}

// Portable installations have "file-relative://" for files on their own drive.
ft::Path nativePath(const char* url) {
	if (!string_view(url).starts_with("file-relative://")) return ft::native(url);
	pfc::string8 path;
	if (!filesystem::g_get_native_path(url,path)) throw runtime_error("cannot resolve relative path");
	return ft::native(string("file://") + path.c_str());
}

// The same problem usually affects every track, so each message appears once.
void reportOnce(const string& message) {
	static mutex lock;
	static set<string> seen;
	{
		lock_guard guard(lock);
		if (seen.size() > 1000 || !seen.insert(message).second) return;
	}
	report(message);
}

vector<wstring> foldersFor(const metadb_handle_ptr& item, const ft::Path& path) {
	pfc::string8 rel;
	if (!library_manager::get()->get_relative_path(item,rel)) return ft::folders(path,{});
	if (rel.is_empty()) throw runtime_error("empty library path");
	return ft::folders(path,rel.c_str());
}

// Removal gives only the physical path. Remember nonzero subsongs across cache clears.
mutex subsongLock;
map<string,set<uint32_t>> subsongs;

void readTags(const playable_location& loc, file_info& info, abort_callback& abort) {
	auto path = nativePath(loc.get_path());
	if (!path.root) return;
	auto item = metadb::get()->handle_create(loc);
	auto dirs = foldersFor(item,path);
	vector<ft::Parsed> files;
	vector<ft::Layer> layers;
	vector<wstring> paths;
	for (auto it = dirs.rbegin(); it != dirs.rend(); ++it) {
		abort.check();
		ft::Parsed file;
		try { file = cache.get(*it, report, [&] { abort.check(); }); }
		catch (const exception_aborted&) { throw; }
		catch (const exception& e) {
			report(ft::utf8(*it) + ": " + e.what());
			continue;
		}
		if (!file) continue;
		auto relative = ft::utf8(path.name.substr(it->size() + 1));
		replace(relative.begin(), relative.end(), '\\', '/');
		files.push_back(file);
		layers.push_back({file.get(),relative});
		paths.push_back(ft::sidecar(*it));
	}
	auto changes = ft::merge(layers);
	if (changes.tags.empty()) return;
	abort.check();
	if (loc.get_subsong_index()) {
		lock_guard guard(subsongLock);
		subsongs[loc.get_path()].insert(loc.get_subsong_index());
	}
	// Mark first, so even a partial update is protected.
	info.info_set(marker, ft::utf8(paths.at(changes.nearest)).c_str());
	for (auto i = info.meta_get_count(); i > 0; --i) {
		if (changes.tags.contains(ft::normalize(info.meta_enum_name(i-1)))) info.meta_remove_index(i-1);
	}
	for (auto& [name, values] : changes.tags) {
		const char* field = name == "ALBUMARTIST" ? "ALBUM ARTIST" : name.c_str();
		if (name.find('\0') != string::npos || !file_info::g_is_valid_field_name(field)) continue;
		for (auto& value : values) {
			if (value.find('\0') == string::npos) info.meta_add(field,value.c_str());
		}
	}
}

bool protectedItem(const metadb_handle_ptr& item, const ft::Path& path, abort_callback& abort, bool& known) {
	metadb_info_container::ptr cached, browse;
	item->get_browse_info_ref(cached,browse);
	if (cached.is_valid()) {
		known = true;
		if (cached->info().info_get(marker)) return true;
	}
	if (browse.is_valid() && browse->info().info_get(marker)) return true;
	if (item->get_async_info_ref(cached) && cached->info().info_get(marker)) return true;
	// Never rely on a cached negative lookup before modifying audio.
	for (auto& dir : foldersFor(item,path)) {
		abort.check();
		WIN32_FIND_DATAW data{};
		if (ft::probe(ft::sidecar(dir), data)) return true;
	}
	return false;
}

bool blockWrite() {
	throw exception_io_denied("folder.tags: Tag writing and removal are disabled for covered tracks. "
		"Edit folder.tags instead. After deleting a sidecar, use folder.tags > Reload.");
}

bool allowWrite(const char* url, uint32_t index, const file_info* info, abort_callback& abort) {
	try {
		abort.check();
		if (!info || !info->info_get(marker)) {
			auto path = nativePath(url);
			if (!path.root) return true;
			set<uint32_t> indices{index};
			if (!info) {
				lock_guard guard(subsongLock);
				auto it = subsongs.find(url);
				if (it != subsongs.end()) indices.insert(it->second.begin(),it->second.end());
			}
			bool safe = true, known = false;
			for (auto id : indices) {
				auto item = metadb::get()->handle_create(url,id);
				if (protectedItem(item,path,abort,known)) { safe = false; break; }
			}
			// A path-only removal with no known subsong could miss cached overrides.
			if (safe && (info || known)) return true;
		}
	} catch (const exception_aborted&) { throw; }
	catch (...) { abort.check(); }
	return blockWrite();
}

class Filter : public input_info_filter {
public:
	void filter_info_read(const playable_location& loc, file_info& info, abort_callback& abort) override {
		try { readTags(loc,info,abort); }
		catch (const exception_aborted&) { throw; }
		catch (const exception& e) { reportOnce(string("not applied: ") + e.what()); }
		catch (...) { abort.check(); }
	}
	bool filter_info_write(const playable_location& loc, file_info& info, abort_callback& abort) override {
		return allowWrite(loc.get_path(),loc.get_subsong_index(),&info,abort);
	}
	void on_info_remove(const char* path, abort_callback& abort) override { allowWrite(path,0,nullptr,abort); }
	GUID get_guid() override { return filterId; }
	GUID get_preferences_guid() override { return branchId; }
	const char* get_name() override { return marker; }
	bool supports_fallback() override { return false; }
	bool write_fallback(const playable_location&, const file_info&, abort_callback&) override { return false; }
	void remove_tags_fallback(const char*, abort_callback&) override {}
};
service_factory_single_t<Filter> filterFactory;

// foo_tags (m-TAGS) opens every *.tags file and would list the entries as tracks.
// This decoder takes files named folder.tags first and says they have none.
class NoTracks : public input_stubs {
public:
	void open(service_ptr_t<file>, const char*, t_input_open_reason reason, abort_callback&) {
		if (reason != input_open_info_read) throw exception_io_unsupported_format();
	}
	unsigned get_subsong_count() { return 0; }
	t_uint32 get_subsong(unsigned) { throw exception_io_unsupported_format(); }
	void get_info(t_uint32, file_info&, abort_callback&) { throw exception_io_unsupported_format(); }
	t_filestats2 get_stats2(uint32_t, abort_callback&) { return {}; }
	void decode_initialize(t_uint32, unsigned, abort_callback&) { throw exception_io_unsupported_format(); }
	bool decode_run(audio_chunk&, abort_callback&) { return false; }
	bool decode_can_seek() { return false; }
	void decode_seek(double, abort_callback&) {}
	void retag_set_info(t_uint32, const file_info&, abort_callback&) { throw exception_tagging_unsupported(); }
	void retag_commit(abort_callback&) { throw exception_tagging_unsupported(); }
	void remove_tags(abort_callback&) { throw exception_tagging_unsupported(); }
	static bool g_is_our_content_type(const char*) { return false; }
	static bool g_is_our_path(const char* path, const char*) {
		string_view s(path);
		return s.substr(s.find_last_of("\\/") + 1) == "folder.tags";
	}
	static const char* g_get_name() { return "folder.tags (hides the file from other decoders)"; }
	static GUID g_get_guid() { return {0x5d6828cb,0xa514,0x49e9,{0x9c,0xa2,0xd3,0x8c,0x80,0x11,0x58,0xfa}}; }
};
input_factory_t<NoTracks> noTracksFactory;

void reload(metadb_handle_list_cref items) {
	cache.clear();
	metadb_io_v2::get()->load_info_async(items,metadb_io::load_info_force,core_api::get_main_window(),0,nullptr);
}

wstring albumFolder(metadb_handle_list_cref items) {
	auto first = nativePath(items[0]->get_path());
	for (auto& dir : foldersFor(items[0],first)) {
		fb2k::mainAborter().check();
		WIN32_FIND_DATAW data{};
		if (ft::probe(ft::sidecar(dir),data)) return dir;
	}
	ft::Path folder{first.parent(),first.root};
	auto parent = folder.parent();
	bool several = false;
	for (size_t i = 1; i < items.get_count(); ++i) {
		auto other = nativePath(items[i]->get_path());
		other.name = other.parent();
		if (other.name == folder.name) continue;
		if (parent.empty() || other.parent() != parent) return folder.name;
		several = true;
	}
	return several ? parent : folder.name;
}

wstring quote(const wstring& path) {
	if (path.empty() || path.find('"') != path.npos) throw runtime_error("Invalid path");
	// A backslash before the closing quote must be doubled.
	auto end = path.find_last_not_of(L'\\');
	return L"\"" + path + wstring(path.size() - (end + 1), L'\\') + L"\"";
}

void edit(metadb_handle_list_cref selection) {
	auto exe = ft::wide(editor.get().c_str());
	if (exe.empty()) {
		exe = ft::wide(core_api::get_my_full_path());
		exe.resize(exe.find_last_of(L"\\/") + 1);
		exe += L"foldertags-gui.exe";
	}
	auto items = make_shared<metadb_handle_list>(selection);
	fb2k::splitTask([exe,items] {
		try {
			auto dir = albumFolder(*items);
			if (dir.size() >= MAX_PATH) dir = ft::extended(dir);
			auto cmd = quote(exe) + L" " + quote(dir);
			STARTUPINFOW startup{sizeof(startup)};
			PROCESS_INFORMATION process{};
			fb2k::mainAborter().check();
			if (!CreateProcessW(exe.c_str(),cmd.data(),nullptr,nullptr,FALSE,0,nullptr,nullptr,&startup,&process))
				throw runtime_error("Cannot start foldertags-gui.exe. Set its full path in Preferences > Advanced > Tools > folder.tags.");
			CloseHandle(process.hThread);
			unique_ptr<void,decltype(&CloseHandle)> handle(process.hProcess,CloseHandle);
			fb2k::mainAborter().waitForEvent(handle.get());
			fb2k::inMainThread([items] {
				if (!core_api::is_shutting_down()) reload(*items);
			});
		} catch (const exception_aborted&) {}
		catch (const exception& e) {
			fb2k::inMainThread([message = string(e.what())] {
				if (!core_api::is_shutting_down()) popup_message::g_show(message.c_str(),marker);
			});
		}
	});
}

bool nativeItem(const metadb_handle_ptr& item) {
	try { return nativePath(item->get_path()).root != 0; }
	catch (...) { return false; }
}

class Menu : public contextmenu_item_simple {
public:
	GUID get_parent() override { return menuId; }
	unsigned get_num_items() override { return 2; }
	GUID get_item_guid(unsigned index) override { return commands[index]; }
	void get_item_name(unsigned index, pfc::string_base& out) override {
		out = index ? "Edit folder.tags" : "Reload";
	}
	bool get_item_description(unsigned index, pfc::string_base& out) override {
		out = index ? "Open the album in foldertags." : "Clear the folder.tags cache and reread the selected tracks.";
		return true;
	}
	bool context_get_display(unsigned index, metadb_handle_list_cref data, pfc::string_base& out,
		unsigned& flags, const GUID& caller) override {
		for (size_t i = 0; i < data.get_count(); ++i)
			if (nativeItem(data[i])) return contextmenu_item_simple::context_get_display(index,data,out,flags,caller);
		return false;
	}
	void context_command(unsigned index, metadb_handle_list_cref data, const GUID&) override {
		metadb_handle_list items;
		for (size_t i = 0; i < data.get_count(); ++i) if (nativeItem(data[i])) items.add_item(data[i]);
		if (!items.get_count()) return;
		if (index) edit(items);
		else reload(items);
	}
};
contextmenu_item_factory_t<Menu> menuFactory;
}
