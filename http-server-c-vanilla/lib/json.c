/*
 * Simplified JSON parser for flat JSON objects only
 * Based on the original jsonc.c but simplified for simple key-value extraction
 */

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/**
 * jsonstr: zero terminated UTF-8 string
 * key: simple key name (no nested paths)
 * returns the value in a malloc'd string or NULL
 */
char *json_get(const char *jsonstr, const char *key)
{
    if (!jsonstr || !jsonstr[0] || !key) return NULL;
    
    const unsigned char *c = (const unsigned char*)jsonstr;
    int in_string = 0;
    int escape_next = 0;
    char current_key[256] = {0};
    int key_index = 0;
    int looking_for_key = 1;
    int key_found = 0;
    const unsigned char *value_start = NULL;
    const unsigned char *value_end = NULL;
    
    while (*c) {
        unsigned char ch = *c;
        
        if (escape_next) {
            escape_next = 0;
            c++;
            continue;
        }
        
        switch (ch) {
            case '"':
                in_string = !in_string;
                if (!in_string) {
                    // End of string
                    if (looking_for_key) {
                        // We just finished reading a key
                        current_key[key_index] = '\0';
                        if (strcmp(current_key, key) == 0) {
                            key_found = 1;
                            looking_for_key = 0;
                        } else {
                            key_index = 0;
                        }
                    } else if (key_found) {
                        // We just finished reading the value
                        value_end = c;
                        if (value_start && value_end > value_start) {
                            int len = value_end - value_start;
                            char *ret = malloc(len + 1);
                            if (ret) {
                                memcpy(ret, value_start, len);
                                ret[len] = '\0';
                                return ret;
                            }
                        }
                    }
                } else {
                    // Start of string
                    if (looking_for_key) {
                        key_index = 0;
                    } else if (key_found) {
                        value_start = c + 1;
                    }
                }
                break;
                
            case '\\':
                escape_next = 1;
                break;
                
            case ':':
                if (key_found) {
                    // Skip whitespace after colon
                    c++;
                    while (*c && *c <= ' ') c++;
                    if (*c) {
                        if (*c == '"') {
                            // String value - start after the quote
                            value_start = c + 1;
                        } else {
                            // Non-string value - start at current position
                            value_start = c;
                        }
                    }
                    continue;
                }
                break;
                
            case ',':
            case '}':
            case ']':
                if (key_found && !in_string) {
                    // End of value
                    if (value_start) {
                        value_end = c;
                        if (value_end > value_start) {
                            int len = value_end - value_start;
                            char *ret = malloc(len + 1);
                            if (ret) {
                                memcpy(ret, value_start, len);
                                ret[len] = '\0';
                                return ret;
                            }
                        }
                    }
                    key_found = 0;
                    looking_for_key = 1;
                }
                break;
                
            default:
                if (in_string && looking_for_key) {
                    if (key_index < 255) {
                        current_key[key_index++] = ch;
                    }
                }
                break;
        }
        c++;
    }
    
    // Handle case where value is at the end
    if (key_found && value_start) {
        value_end = c;
        if (value_end > value_start) {
            int len = value_end - value_start;
            char *ret = malloc(len + 1);
            if (ret) {
                memcpy(ret, value_start, len);
                ret[len] = '\0';
                return ret;
            }
        }
    }
    
    return NULL;
}

void json_print(const unsigned char *s)
{
    if (*s == '"') s++;
    while (*s && *s != ',' && *s != '{' && *s != '[' && *s != ']' && *s != '}' && *s != '"' && *s != '\r' && *s != '\n')
        putchar(*s++);
}

void json_dump(const char *jsonstr)
{
    if (!jsonstr || !jsonstr[0]) return;
    
    const unsigned char *c = (const unsigned char*)jsonstr;
    int in_string = 0;
    int escape_next = 0;
    char current_key[256] = {0};
    int key_index = 0;
    int looking_for_key = 1;
    
    while (*c) {
        unsigned char ch = *c;
        
        if (escape_next) {
            escape_next = 0;
            c++;
            continue;
        }
        
        switch (ch) {
            case '"':
                in_string = !in_string;
                if (!in_string) {
                    // End of string
                    if (looking_for_key) {
                        printf("%s", current_key);
                        key_index = 0;
                        looking_for_key = 0;
                    }
                } else {
                    // Start of string
                    if (looking_for_key) {
                        key_index = 0;
                    }
                }
                break;
                
            case '\\':
                escape_next = 1;
                break;
                
            case ':':
                if (!looking_for_key) {
                    printf("\t\t");
                }
                break;
                
            case ',':
            case '}':
            case ']':
                if (!in_string) {
                    printf("\n");
                    looking_for_key = 1;
                }
                break;
                
            default:
                if (in_string && looking_for_key) {
                    if (key_index < 255) {
                        current_key[key_index++] = ch;
                    }
                } else if (in_string && !looking_for_key) {
                    putchar(ch);
                }
                break;
        }
        c++;
    }
}
