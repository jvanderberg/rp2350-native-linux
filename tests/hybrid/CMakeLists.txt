cmake_minimum_required(VERSION 3.16)
include($ENV{PICO_SDK_PATH}/external/pico_sdk_import.cmake)
project(hybrid C CXX ASM)
pico_sdk_init()
add_executable(hybrid main.c pressure.c switch.S)
target_link_libraries(hybrid pico_stdlib hardware_psram)
pico_set_binary_type(hybrid no_flash)

# The application is linked independently. There are no calls back into
# the supervisor, only SVC, so it needs neither veneers nor a shared GOT.
find_package(Python3 REQUIRED COMPONENTS Interpreter)
set(src ${CMAKE_CURRENT_SOURCE_DIR})
set(arm -mcpu=cortex-m33 -mthumb -mfloat-abi=soft)
foreach(app IN ITEMS ring mix)
    set(dir ${CMAKE_CURRENT_BINARY_DIR}/${app})
    file(MAKE_DIRECTORY ${dir})
    set(outputs ${dir}/user.bin ${dir}/data.bin ${dir}/fixups.bin)
    add_custom_command(OUTPUT ${outputs}
        COMMAND ${CMAKE_C_COMPILER} ${arm} -Os -ffixed-r9 -ffreestanding
                -DAPP_${app} -S ${src}/user.c -o user.s
        COMMAND ${Python3_EXECUTABLE} ${src}/pack.py prepare user.s wide.s
        COMMAND ${CMAKE_C_COMPILER} ${arm} -nostdlib -Wl,--build-id=none,--emit-relocs
                -T ${src}/user.ld wide.s -o user.elf
        COMMAND ${Python3_EXECUTABLE} ${src}/pack.py user.elf ${CMAKE_OBJDUMP} ${CMAKE_OBJCOPY}
        WORKING_DIRECTORY ${dir}
        DEPENDS user.c user.ld abi.h pack.py VERBATIM)
    set_property(SOURCE switch.S APPEND PROPERTY OBJECT_DEPENDS "${outputs}")
endforeach()
