#pragma once
#include <map>
#include <string>
#include <string_view>
#include <vector>

namespace ft {
using Values = std::vector<std::string>;
using Tags = std::map<std::string, Values>;
struct Entry {
	std::string target;
	Tags tags;
};
using File = std::vector<Entry>;
struct Layer {
	const File* file;
	std::string relative;
};
struct Changes {
	Tags tags; // Empty values remove a field.
	size_t nearest = std::string::npos;
};

std::wstring wide(std::string_view text);
std::string utf8(std::wstring_view text);
std::string normalize(std::string_view key);
File parse(std::string_view bytes);
Changes merge(const std::vector<Layer>& outerFirst);

// The string, array and object subset used by sidecars and the test corpus.
struct Json {
	char type;
	std::string text;
	std::vector<Json> array;
	std::map<std::string, Json> object;
};
Json json(std::string_view bytes);
}
