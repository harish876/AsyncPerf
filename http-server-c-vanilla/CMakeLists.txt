cmake_minimum_required(VERSION 3.16)

project(http_server_c)

file(GLOB_RECURSE SOURCE_FILES src/*.c src/*.h)
file(GLOB_RECURSE LIB_SOURCE_FILES lib/*.c lib/*.h)

set(CMAKE_CXX_STANDARD 23) # Correctly set the C++ standards
set(CMAKE_C_STANDARD 11) # Correctly set the C standard
set(CMAKE_CXX_FLAGS "${CMAKE_CXX_FLAGS} -O3 -ggdb")
set(CMAKE_C_FLAGS "${CMAKE_C_FLAGS} -O3 -ggdb")

# Add vcpkg toolchain file
if(DEFINED ENV{VCPKG_ROOT})
    set(CMAKE_TOOLCHAIN_FILE "$ENV{VCPKG_ROOT}/scripts/buildsystems/vcpkg.cmake")
endif()

find_package(unofficial-http-parser CONFIG REQUIRED)

# Include the lib directory for header files
include_directories(${CMAKE_SOURCE_DIR}/lib)

include(FetchContent)

# Let CMake download yyjson
FetchContent_Declare(
    yyjson
    GIT_REPOSITORY https://github.com/ibireme/yyjson.git
    GIT_TAG master # master, or version number, e.g. 0.6.0
)
FetchContent_GetProperties(yyjson)

if(NOT yyjson_POPULATED)
    FetchContent_Populate(yyjson)
    add_subdirectory(${yyjson_SOURCE_DIR} ${yyjson_BINARY_DIR} EXCLUDE_FROM_ALL)
endif()

# Include the http-parser directory for header files
include_directories(${unofficial-http-parser_INCLUDE_DIRS})

add_library(json STATIC lib/json.c)
add_library(thread_pool STATIC lib/thread_pool.c)
add_library(connection_handler STATIC lib/connection_handler.c)
add_library(server STATIC lib/server.c)
add_library(logging STATIC lib/logging.c)

# Link the http-parser library to the connection_handler library
target_link_libraries(connection_handler PRIVATE unofficial::http_parser::http_parser yyjson logging json)
target_link_libraries(server PRIVATE connection_handler thread_pool logging json)

add_executable(http_server_c ${SOURCE_FILES})

target_link_libraries(http_server_c PRIVATE pthread unofficial::http_parser::http_parser thread_pool connection_handler server logging)

# Add an option to toggle the use of http-parser
option(USE_HTTP_PARSER "Set to ON to use http-parser, OFF for manual parsing" OFF)

# Add an option to toggle the use of custom JSON parser
option(CUSTOM_JSON "Set to ON to use custom JSON parser, OFF for yyjson" ON)

add_definitions(-DLOG_LEVEL=LOG_LEVEL_INFO)

# Pass the options as compile definitions
if(USE_HTTP_PARSER)
    target_compile_definitions(connection_handler PRIVATE USE_HTTP_PARSER=1)
else()
    target_compile_definitions(connection_handler PRIVATE USE_HTTP_PARSER=0)
endif()

if(CUSTOM_JSON)
    target_compile_definitions(connection_handler PRIVATE CUSTOM_JSON=1)
else()
    target_compile_definitions(connection_handler PRIVATE CUSTOM_JSON=0)
endif()