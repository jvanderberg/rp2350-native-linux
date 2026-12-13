# SPDX-License-Identifier: MIT
PYTHON ?= python3
BUILD := ../../../out/coral-rush
ROM := $(BUILD)/CoralRush.sfc

all: $(ROM)

$(ROM): race.s art.py sprites.py projection.py artwork/title.png artwork/routes.png sound.py lorom.cfg Makefile
	mkdir -p $(BUILD)
	$(PYTHON) art.py $(BUILD)
	$(PYTHON) sound.py $(BUILD)
	ca65 -g -I $(BUILD) --bin-include-dir $(BUILD) -o $(BUILD)/race.o race.s
	ld65 -C lorom.cfg -Ln $(BUILD)/labels.txt -m $(BUILD)/race.map -o $@ $(BUILD)/race.o
	$(PYTHON) -c 'import sys, pathlib, struct; p = pathlib.Path(sys.argv[1]); b = bytearray(p.read_bytes()); s = sum(b) & 65535; struct.pack_into("<HH", b, 0x7fdc, s ^ 65535, s); p.write_bytes(b)' $@

.PHONY: all test
test: $(ROM)
	$(PYTHON) test.py $(ROM) "$(CORE)"
