# SPDX-License-Identifier: MIT
# Run in a separate build directory, once per core. Use upstream's source
# lists, including every mapper in FCEUmm, without building shared libraries.
here := $(dir $(abspath $(lastword $(MAKEFILE_LIST))))
ifeq ($(core),nes)
CORE_DIR := src
include Makefile.common
flags := $(INCFLAGS) $(COREDEFINES) -DHAVE_NO_LANGEXTRA
else ifeq ($(core),snes)
CORE_DIR := source
LIBRETRO_DIR := .
LOAD_FROM_MEMORY := 1
include Makefile.common
flags := $(FLAGS) -DSNES
# Smaller interpreter loops reduce XIP instruction cache misses.
source/cpuops.o source/spc700.o source/getset.o source/cpuexec.o: CFLAGS := -Os
else
$(error set core=nes or core=snes)
endif

CFLAGS ?= -O2
common := -std=gnu11 -ffunction-sections -fdata-sections -fno-strict-aliasing -fwrapv -DNDEBUG
objects := $(SOURCES_C:.c=.o)
$(core) snes-4m: player.o $(objects)
	$(CC) $(LDFLAGS) -o $@ $^ -lm
snes-4m: banks.o
banks.o: $(here)banks.c
	$(CC) $(common) $(CFLAGS) -c -o $@ $<
player.o: $(here)player.c
	$(CC) $(common) $(CFLAGS) $(flags) -Wall -Wextra -MMD -c -o $@ $<
%.o: %.c
	$(CC) $(common) $(CFLAGS) $(flags) -MMD -c -o $@ $<
-include player.d $(objects:.o=.d)
