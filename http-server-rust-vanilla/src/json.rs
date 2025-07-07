/*
 * jsonc.c
 * https://gitlab.com/bztsrc/jsonc
 *
 * Copyright (C) 2018 bzt (bztsrc@gitlab)
 *
 * Permission is hereby granted, free of charge, to any person
 * obtaining a copy of this software and associated documentation
 * files (the "Software"), to deal in the Software without
 * restriction, including without limitation the rights to use, copy,
 * modify, merge, publish, distribute, sublicense, and/or sell copies
 * of the Software, and to permit persons to whom the Software is
 * furnished to do so, subject to the following conditions:
 *
 * The above copyright notice and this permission notice shall be
 * included in all copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
 * EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
 * MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
 * NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
 * HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
 * WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
 * OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
 * DEALINGS IN THE SOFTWARE.
 *
 * @brief Memory allocation-free, extremely fast JSON parser in pure ANSI C
 *
 */

// NESTED JSON IS NOT SUPPORTED YET
#[allow(dead_code)]
const JSON_MAXPATHLEVEL: usize = 10;

pub fn json_get(jsonstr: &str, key: &str) -> Option<String> {
    if jsonstr.is_empty() || key.is_empty() {
        return None;
    }

    let bytes = jsonstr.as_bytes();
    let mut i = 0;
    let mut in_string = false;
    let mut escape_next = false;
    let mut current_key = String::new();
    let mut looking_for_key = true;
    let mut key_found = false;
    let mut value_start = 0;

    while i < bytes.len() {
        let ch = bytes[i];

        if escape_next {
            escape_next = false;
            i += 1;
            continue;
        }

        match ch {
            b'"' => {
                in_string = !in_string;
                if !in_string {
                    if looking_for_key {
                        if current_key == key {
                            key_found = true;
                            looking_for_key = false;
                        } else {
                            current_key.clear();
                        }
                    } else if key_found {
                        if value_start < i && i <= bytes.len() {
                            return Some(String::from_utf8_lossy(&bytes[value_start..i]).to_string());
                        }
                    }
                } else {
                    if looking_for_key {
                        current_key.clear();
                    } else if key_found {
                        value_start = i + 1;
                    }
                }
            }
            b'\\' => {
                escape_next = true;
            }
            b':' => {
                if key_found {
                    i += 1;
                    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                        i += 1;
                    }
                    if i < bytes.len() {
                        match bytes[i] {
                            b'"' => {
                                value_start = i + 1;
                            }
                            _ => {
                                value_start = i;
                            }
                        }
                    }
                    continue;
                }
            }
            b',' | b'}' | b']' => {
                if key_found && !in_string {
                    if value_start < i {
                        if value_start < i && i <= bytes.len() {
                            return Some(String::from_utf8_lossy(&bytes[value_start..i]).to_string());
                        }
                    }
                    key_found = false;
                    looking_for_key = true;
                }
            }
            _ => {
                if in_string && looking_for_key {
                    current_key.push(ch as char);
                } else if in_string && key_found {
                }
            }
        }
        i += 1;
    }

    if key_found && value_start < bytes.len() {
        if value_start < bytes.len() {
            return Some(String::from_utf8_lossy(&bytes[value_start..]).to_string());
        }
    }

    None
}

pub fn json_dump(json: &str) {
    if json.is_empty() {
        return;
    }

    let bytes = json.as_bytes();
    let mut i = 0;
    let mut in_string = false;
    let mut escape_next = false;
    let mut current_key = String::new();
    let mut looking_for_key = true;

    while i < bytes.len() {
        let ch = bytes[i];

        if escape_next {
            escape_next = false;
            i += 1;
            continue;
        }

        match ch {
            b'"' => {
                in_string = !in_string;
                if !in_string {
                    if looking_for_key {
                        print!("{}", current_key);
                        current_key.clear();
                        looking_for_key = false;
                    }
                } else {
                    if looking_for_key {
                        current_key.clear();
                    }
                }
            }
            b'\\' => {
                escape_next = true;
            }
            b':' => {
                if !looking_for_key {
                    print!("\t\t");
                }
            }
            b',' | b'}' | b']' => {
                if !in_string {
                    println!();
                    looking_for_key = true;
                }
            }
            _ => {
                if in_string && looking_for_key {
                    current_key.push(ch as char);
                } else if in_string && !looking_for_key {
                    print!("{}", ch as char);
                }
            }
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_debug() {
        let json = r#"{"name":"John","age":30,"city":"New York"}"#;
        println!("Testing JSON: {}", json);
        
        let result = json_get(json, "name");
        println!("json_get(\"name\") = {:?}", result);
        
        let result = json_get(json, "age");
        println!("json_get(\"age\") = {:?}", result);
        
        let result = json_get(json, "city");
        println!("json_get(\"city\") = {:?}", result);
    }

    #[test]
    fn test_simple_json() {
        let json = r#"{"name":"John","age":30,"city":"New York"}"#;
        
        assert_eq!(json_get(json, "name"), Some("John".to_string()));
        assert_eq!(json_get(json, "age"), Some("30".to_string()));
        assert_eq!(json_get(json, "city"), Some("New York".to_string()));
        assert_eq!(json_get(json, "nonexistent"), None);
    }

    #[test]
    fn test_edge_cases() {
        let json = r#"{"id":69,"name":"harish"}"#;
        
        assert_eq!(json_get(json, "id"), Some("69".to_string()));
        assert_eq!(json_get(json, "name"), Some("harish".to_string()));
        assert_eq!(json_get("", "id"), None);
        assert_eq!(json_get(json, ""), None);
    }

    #[test]
    fn test_json_modification() {
        let original_json = r#"{"id":69,"name":"harish"}"#;
        println!("Original JSON: {}", original_json);
        
        let id_str = json_get(original_json, "id").expect("Failed to get id");
        let name_str = json_get(original_json, "name").expect("Failed to get name");
        
        println!("Extracted id = {}", id_str);
        println!("Extracted name = {}", name_str);
        
        let old_id: u32 = id_str.parse().expect("Failed to parse id as u32");
        let new_id = old_id + 1;
        
        println!("Old id = {}, New id = {}", old_id, new_id);
        
        let modified_json = format!(r#"{{"id":{},"name":"{}"}}"#, new_id, name_str);
        println!("Modified JSON: {}", modified_json);
        
        let new_id_str = json_get(&modified_json, "id").expect("Failed to get new id");
        let new_name_str = json_get(&modified_json, "name").expect("Failed to get new name");
        
        println!("New object id = {}", new_id_str);
        println!("New object name = {}", new_name_str);
        
        assert_eq!(old_id, 69);
        assert_eq!(new_id, 70);
        assert_eq!(name_str, "harish");
        assert_eq!(new_id_str, "70");
        assert_eq!(new_name_str, "harish");
        
        println!("JSON modification test passed!");
    }

    #[test]
    fn test_json_modification_c_style() {
        let json6 = r#"{"id":69,"name":"harish"}"#;
        println!("Test 6: JSON object modification");
        println!("Original JSON: {}", json6);
        
        let id_str = json_get(json6, "id");
        let name = json_get(json6, "name");
        
        println!("Extracted id = {}", id_str.as_deref().unwrap_or("NULL"));
        println!("Extracted name = {}", name.as_deref().unwrap_or("NULL"));
        
        let old_id: u32 = id_str.as_ref()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let new_id = old_id + 1;
        
        println!("Old id = {}, New id = {}", old_id, new_id);
        
        let new_json = format!(
            r#"{{"id":{},"name":"{}"}}"#, 
            new_id, 
            name.as_deref().unwrap_or("")
        );
        
        println!("Modified JSON: {}", new_json);
        
        let new_id_str = json_get(&new_json, "id");
        let new_name = json_get(&new_json, "name");
        
        println!("New object id = {}", new_id_str.as_deref().unwrap_or("NULL"));
        println!("New object name = {}", new_name.as_deref().unwrap_or("NULL"));
        
        assert_eq!(old_id, 69);
        assert_eq!(new_id, 70);
        assert_eq!(name.as_deref(), Some("harish"));
        assert_eq!(new_id_str.as_deref(), Some("70"));
        assert_eq!(new_name.as_deref(), Some("harish"));
        
        println!("✓ Test 6 passed\n");
    }
}

