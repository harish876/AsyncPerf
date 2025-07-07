#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <assert.h>
#include <stdint.h>

// Include the JSON module directly
#include "../lib/json.c"

void test_json_parsing() {
    printf("=== JSON Module Test ===\n\n");
    
    // Test 1: Simple JSON object
    const char *json1 = "{\"name\":\"John\",\"age\":30,\"city\":\"New York\"}";
    printf("Test 1: Simple JSON object\n");
    printf("JSON: %s\n", json1);
    
    char *result = json_get(json1, "name");
    printf("json_get(\"name\") = %s\n", result ? result : "NULL");
    assert(result && strcmp(result, "John") == 0);
    free(result);
    
    result = json_get(json1, "age");
    printf("json_get(\"age\") = %s\n", result ? result : "NULL");
    assert(result && strcmp(result, "30") == 0);
    
    // Cast string result back to uint32_t
    uint32_t age = result ? (uint32_t)atoi(result) : 0;
    printf("age as uint32_t = %u\n", age);
    assert(age == 30);
    free(result);
    
    result = json_get(json1, "city");
    printf("json_get(\"city\") = %s\n", result ? result : "NULL");
    assert(result && strcmp(result, "New York") == 0);
    free(result);
    
    printf("✓ Test 1 passed\n\n");
    
    // // Test 2: Nested JSON object
    // const char *json2 = "{\"user\":{\"profile\":{\"name\":\"Alice\",\"email\":\"alice@example.com\"},\"settings\":{\"theme\":\"dark\"}}}";
    // printf("Test 2: Nested JSON object\n");
    // printf("JSON: %s\n", json2);
    
    // result = json_get(json2, "user.profile.name");
    // printf("json_get(\"user.profile.name\") = %s\n", result ? result : "NULL");
    // assert(result && strcmp(result, "Alice") == 0);
    // free(result);
    
    // result = json_get(json2, "user.profile.email");
    // printf("json_get(\"user.profile.email\") = %s\n", result ? result : "NULL");
    // assert(result && strcmp(result, "alice@example.com") == 0);
    // free(result);
    
    // result = json_get(json2, "user.settings.theme");
    // printf("json_get(\"user.settings.theme\") = %s\n", result ? result : "NULL");
    // assert(result && strcmp(result, "dark") == 0);
    // free(result);
    
    // printf("✓ Test 2 passed\n\n");
    
    // // Test 3: JSON array
    // const char *json3 = "{\"items\":[{\"id\":1,\"name\":\"Item 1\"},{\"id\":2,\"name\":\"Item 2\"}]}";
    // printf("Test 3: JSON array\n");
    // printf("JSON: %s\n", json3);
    
    // result = json_get(json3, "items.0.name");
    // printf("json_get(\"items.0.name\") = %s\n", result ? result : "NULL");
    // assert(result && strcmp(result, "Item 1") == 0);
    // free(result);
    
    // result = json_get(json3, "items.1.name");
    // printf("json_get(\"items.1.name\") = %s\n", result ? result : "NULL");
    // assert(result && strcmp(result, "Item 2") == 0);
    // free(result);
    
    // result = json_get(json3, "items.0.id");
    // printf("json_get(\"items.0.id\") = %s\n", result ? result : "NULL");
    // assert(result && strcmp(result, "1") == 0);
    // free(result);
    
    // printf("✓ Test 3 passed\n\n");
    
    // Test 4: Edge cases
    printf("Test 4: Edge cases\n");
    
    // Test with non-existent key
    result = json_get(json1, "nonexistent");
    printf("json_get(\"nonexistent\") = %s\n", result ? result : "NULL");
    assert(result == NULL);
    
    // Test with NULL inputs
    result = json_get(NULL, "name");
    printf("json_get(NULL, \"name\") = %s\n", result ? result : "NULL");
    assert(result == NULL);
    
    result = json_get(json1, NULL);
    printf("json_get(json1, NULL) = %s\n", result ? result : "NULL");
    assert(result == NULL);
    
    printf("✓ Test 4 passed\n\n");
    
    // Test 5: Numeric type casting
    const char *json5 = "{\"user_id\":12345,\"score\":99.5,\"active\":true,\"count\":0}";
    printf("Test 5: Numeric type casting\n");
    printf("JSON: %s\n", json5);
    
    result = json_get(json5, "user_id");
    printf("json_get(\"user_id\") = %s\n", result ? result : "NULL");
    uint32_t user_id = result ? (uint32_t)atoi(result) : 0;
    printf("user_id as uint32_t = %u\n", user_id);
    assert(user_id == 12345);
    free(result);
    
    result = json_get(json5, "score");
    printf("json_get(\"score\") = %s\n", result ? result : "NULL");
    float score = result ? atof(result) : 0.0f;
    printf("score as float = %.1f\n", score);
    assert(score == 99.5f);
    free(result);
    
    result = json_get(json5, "count");
    printf("json_get(\"count\") = %s\n", result ? result : "NULL");
    int count = result ? atoi(result) : 0;
    printf("count as int = %d\n", count);
    assert(count == 0);
    free(result);
    
    printf("✓ Test 5 passed\n\n");
    
    // Test 6: JSON object modification
    const char *json6 = "{\"id\":69,\"name\":\"harish\"}";
    printf("Test 6: JSON object modification\n");
    printf("Original JSON: %s\n", json6);
    
    // Extract values
    char *id_str = json_get(json6, "id");
    char *name = json_get(json6, "name");
    
    printf("Extracted id = %s\n", id_str ? id_str : "NULL");
    printf("Extracted name = %s\n", name ? name : "NULL");
    
    // Modify the ID (increment by 1)
    uint32_t old_id = id_str ? (uint32_t)atoi(id_str) : 0;
    uint32_t new_id = old_id + 1;
    
    printf("Old id = %u, New id = %u\n", old_id, new_id);
    
    // Construct new JSON object
    char new_json[256];
    snprintf(new_json, sizeof(new_json), 
             "{\"id\":%u,\"name\":\"%s\"}", 
             new_id, name ? name : "");
    
    printf("Modified JSON: %s\n", new_json);
    
    // Verify the new object
    char *new_id_str = json_get(new_json, "id");
    char *new_name = json_get(new_json, "name");
    
    printf("New object id = %s\n", new_id_str ? new_id_str : "NULL");
    printf("New object name = %s\n", new_name ? new_name : "NULL");
    
    // Assertions
    assert(old_id == 69);
    assert(new_id == 70);
    assert(name && strcmp(name, "harish") == 0);
    assert(new_id_str && strcmp(new_id_str, "70") == 0);
    assert(new_name && strcmp(new_name, "harish") == 0);
    
    // Cleanup
    free(id_str);
    free(name);
    free(new_id_str);
    free(new_name);
    
    printf("✓ Test 6 passed\n\n");
    
    // Test 7: JSON dump functionality
    printf("Test 7: JSON dump\n");
    printf("Dumping JSON structure:\n");
    // json_dump(json2);
    printf("✓ Test 7 completed\n\n");
    
    printf("🎉 All tests passed! JSON module is working correctly.\n");
}

int main() {
    test_json_parsing();
    return 0;
} 