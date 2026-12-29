#pragma once
#include "core.h"
#include <algorithm>
#include <stdexcept>

namespace ft {
// Keep the final separator on drive and share roots.
struct Path {
	std::wstring name;
	size_t root = 0;

	std::wstring parent() const {
		if (name.size() <= root) return {};
		return name.substr(0, std::max(root, name.rfind(L'\\')));
	}
};

inline Path native(std::string_view url) {
	if (!url.starts_with("file://")) return {};
	auto path = wide(url.substr(7));
	std::replace(path.begin(), path.end(), L'/', L'\\');
	if (path.starts_with(L"\\\\?\\UNC\\")) path = L"\\\\" + path.substr(8);
	else if (path.starts_with(L"\\\\?\\")) path.erase(0, 4);
	if (path.starts_with(L"\\") && path.size() >= 4 && path[2] == ':') path.erase(0,1);
	if (path.size() > 3 && path[1] == ':' && path[2] == '\\' &&
		((path[0] >= 'a' && path[0] <= 'z') || (path[0] >= 'A' && path[0] <= 'Z')))
		return {path,3};
	if (path.starts_with(L"\\\\") && !path.starts_with(L"\\\\.\\")) {
		auto server = path.find(L'\\', 2);
		if (server != path.npos && server > 2) {
			auto share = path.find(L'\\', server + 1);
			if (share != path.npos && share > server + 1) return {path,share + 1};
		}
	}
	throw std::runtime_error("invalid native file path");
}

inline std::wstring extended(const std::wstring& path) {
	if (path.starts_with(L"\\\\?\\")) return path;
	if (path.starts_with(L"\\\\")) return L"\\\\?\\UNC\\" + path.substr(2);
	return L"\\\\?\\" + path;
}

inline std::vector<std::wstring> folders(Path path, std::string_view relative) {
	// The relative path has one separator per folder below the library root.
	size_t count = relative.empty() ? std::string::npos : std::count_if(relative.begin(), relative.end(),
		[](char c) { return c == '/' || c == '\\'; });
	std::vector<std::wstring> result;
	while (count && (path.name = path.parent()).size() > path.root) {
		result.push_back(path.name);
		--count;
	}
	return result;
}
}
