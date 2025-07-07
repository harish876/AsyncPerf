CC = gcc
CFLAGS = -Wall -Wextra -std=c99 -O2
TARGET_JSON = ../build/test_json
SOURCE_JSON = test_json.c

.PHONY: all test test-json test-builder clean

all: $(TARGET_JSON)

$(TARGET_JSON): $(SOURCE_JSON)
	@mkdir -p ../build
	$(CC) $(CFLAGS) -o $(TARGET_JSON) $(SOURCE_JSON)

test: test-json

test-json: $(TARGET_JSON)
	./$(TARGET_JSON)

clean:
	rm -f $(TARGET_JSON)

# Quick test commands
quick: test