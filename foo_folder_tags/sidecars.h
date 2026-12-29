#pragma once
#include "paths.h"
#include <windows.h>
#include <memory>
#include <functional>
#include <mutex>
#include <system_error>
#include <unordered_map>

namespace ft {
using Report = std::function<void(const std::string&)>;
using Check = std::function<void()>;
using Parsed = std::shared_ptr<const File>;

inline std::wstring sidecar(const std::wstring& dir) { return dir + L"\\folder.tags"; }

inline bool probe(const std::wstring& path, WIN32_FIND_DATAW& data) {
	auto h = FindFirstFileExW(extended(path).c_str(), FindExInfoBasic, &data, FindExSearchNameMatch, nullptr, 0);
	if (h == INVALID_HANDLE_VALUE) {
		auto err = GetLastError();
		if (err == ERROR_FILE_NOT_FOUND) return false;
		throw std::runtime_error("cannot check folder.tags (Windows error " + std::to_string(err) + ")");
	}
	FindClose(h);
	return !(data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) && std::wstring_view(data.cFileName) == L"folder.tags";
}

class Cache {
	struct Node {
		std::mutex lock;
		ULONGLONG until = 0;
		FILETIME time{};
		uint64_t size = 0;
		bool loaded = false;
		Parsed file;
	};
	std::mutex lock;
	std::unordered_map<std::wstring,std::shared_ptr<Node>> nodes;
	std::unordered_map<std::wstring,FILETIME> reported;

	static File read(const std::wstring& path, const Check& check) {
		auto h = CreateFileW(extended(path).c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_DELETE,
			nullptr, OPEN_EXISTING, FILE_FLAG_SEQUENTIAL_SCAN, nullptr);
		if (h == INVALID_HANDLE_VALUE) throw std::system_error(GetLastError(),std::system_category(),"cannot open file");
		std::unique_ptr<void,decltype(&CloseHandle)> handle(h, CloseHandle);
		std::string bytes;
		char block[16384];
		for (;;) {
			check();
			DWORD n;
			if (!ReadFile(h, block, sizeof block, &n, nullptr)) throw std::system_error(GetLastError(),std::system_category(),"read failed");
			if (!n) return parse(bytes);
			bytes.append(block, n);
		}
	}

	static void missing(const std::wstring& dir, const File& file, const Report& report, const Check& check) {
		if (dir.starts_with(L"\\\\") || GetDriveTypeW(dir.substr(0,3).c_str()) != DRIVE_FIXED) return;
		for (auto& e : file) {
			if (e.target.empty() || e.target.find_first_of("\\:*?\"<>|") != std::string::npos ||
				e.target.find('\0') != std::string::npos) continue;
			check();
			auto target = wide(e.target);
			std::replace(target.begin(),target.end(),L'/',L'\\');
			if (GetFileAttributesW(extended(dir + L"\\" + target).c_str()) == INVALID_FILE_ATTRIBUTES) {
				auto err = GetLastError();
				if (err == ERROR_FILE_NOT_FOUND || err == ERROR_PATH_NOT_FOUND)
					report(utf8(sidecar(dir)) + ": missing @ " + e.target);
			}
		}
	}
public:
	void clear() {
		std::lock_guard guard(lock);
		nodes.clear();
	}
	Parsed get(const std::wstring& dir, const Report& report, const Check& check) {
		std::shared_ptr<Node> node;
		{
			std::lock_guard guard(lock);
			auto& slot = nodes[dir];
			if (!slot) slot = std::make_shared<Node>();
			node = slot;
		}
		// Different folders can be fetched concurrently.
		std::unique_lock guard(node->lock);
		if (GetTickCount64() < node->until) return node->file;
		auto path = sidecar(dir);
		WIN32_FIND_DATAW data{};
		if (!probe(path, data)) {
			node->loaded = false;
			node->file.reset();
			node->until = GetTickCount64() + 2000;
			return {};
		}
		auto size = (uint64_t(data.nFileSizeHigh) << 32) | data.nFileSizeLow;
		if (node->loaded && node->size == size && CompareFileTime(&node->time,&data.ftLastWriteTime) == 0) {
			node->until = GetTickCount64() + 2000;
			return node->file;
		}
		Parsed parsed;
		std::string error;
		bool retry = false;
		try { parsed = std::make_shared<File>(read(path, check)); }
		catch (const std::system_error& e) { error = e.what(); retry = true; }
		catch (const std::runtime_error& e) { error = e.what(); }
		node->file = parsed;
		node->size = size;
		node->time = data.ftLastWriteTime;
		node->loaded = !retry;
		node->until = GetTickCount64() + 2000;
		guard.unlock();
		if (parsed) missing(dir, *parsed, report, check);
		else {
			{
				std::lock_guard global(lock);
				auto [it, fresh] = reported.emplace(path, data.ftLastWriteTime);
				if (!fresh && CompareFileTime(&it->second,&data.ftLastWriteTime) == 0) return {};
				it->second = data.ftLastWriteTime;
			}
			report(utf8(path) + ": " + error);
		}
		return parsed;
	}
};
}
