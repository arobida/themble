use tree_sitter::{Node, Parser};

use crate::file_walker::parser_language;

use crate::types::Chunk;

const DESIRED_CHUNK_LENGTH_CHARS: usize = 1500;

#[derive(Default)]
struct ChunkBoundary {
    scope: Option<String>,
    is_test: bool,
    start: usize,
    end: usize,
}

fn is_definition_node(language: &str, node: &Node) -> bool {
    let kind = node.kind();
    match language {
        "rust" => matches!(
            kind,
            "function_item"
                | "impl_item"
                | "struct_item"
                | "enum_item"
                | "trait_item"
                | "mod_item"
                | "const_item"
                | "static_item"
                | "type_item"
                | "macro_definition"
                | "attribute_item"
        ),
        "python" => matches!(
            kind,
            "function_definition" | "class_definition" | "decorated_definition"
        ),
        "javascript" => matches!(
            kind,
            "function_declaration"
                | "method_definition"
                | "method_signature"
                | "class_declaration"
                | "export_statement"
                | "lexical_declaration"
                | "variable_declaration"
        ),
        "typescript" => matches!(
            kind,
            "function_declaration"
                | "method_definition"
                | "method_signature"
                | "class_declaration"
                | "interface_declaration"
                | "type_alias_declaration"
                | "enum_declaration"
                | "export_statement"
                | "lexical_declaration"
                | "variable_declaration"
        ),
        "go" => matches!(
            kind,
            "function_declaration" | "method_declaration" | "type_declaration"
        ),
        "java" => matches!(
            kind,
            "class_declaration"
                | "method_declaration"
                | "interface_declaration"
                | "enum_declaration"
                | "constructor_declaration"
                | "record_declaration"
        ),
        "c" => matches!(
            kind,
            "function_definition" | "struct_specifier" | "enum_specifier" | "declaration"
        ),
        "cpp" => matches!(
            kind,
            "function_definition"
                | "class_specifier"
                | "struct_specifier"
                | "enum_specifier"
                | "declaration"
                | "namespace_definition"
                | "template_declaration"
        ),
        "kotlin" => matches!(
            kind,
            "class_declaration"
                | "object_declaration"
                | "function_declaration"
                | "property_declaration"
                | "type_alias"
                | "companion_object"
                | "secondary_constructor"
        ),
        "ruby" => matches!(
            kind,
            "method" | "singleton_method" | "class" | "module" | "singleton_class" | "assignment"
        ),
        "php" => matches!(
            kind,
            "function_definition"
                | "method_declaration"
                | "class_declaration"
                | "interface_declaration"
                | "trait_declaration"
                | "enum_declaration"
                | "namespace_definition"
        ),
        "swift" => matches!(
            kind,
            "function_declaration"
                | "method_definition"
                | "method_signature"
                | "class_declaration"
                | "protocol_declaration"
                | "extension_declaration"
                | "enum_declaration"
                | "struct_declaration"
                | "property_declaration"
                | "typealias_declaration"
        ),
        _ => false,
    }
}

fn collect_definitions(
    parent: Node<'_>,
    source: &str,
    language: &str,
    scope: Option<&str>,
    inherited_test: bool,
    out: &mut Vec<ChunkBoundary>,
) {
    let mut cursor = parent.walk();
    let mut attributes = None;
    let mut annotated = false;
    for child in parent.named_children(&mut cursor) {
        if child.kind() == "attribute_item" {
            attributes.get_or_insert(child.start_byte());
            let attr = source[child.byte_range()]
                .split_whitespace()
                .collect::<String>();
            annotated |= attr == "#[cfg(test)]" || attr == "#[test]" || attr.ends_with("::test]");
            continue;
        }
        if child.kind().ends_with("comment") {
            continue;
        }
        let start = attributes.take().unwrap_or(child.start_byte());
        let mut is_test = inherited_test || std::mem::take(&mut annotated);
        if !is_definition_node(language, &child) {
            continue;
        }
        let node = match child.kind() {
            "export_statement" => child.child_by_field_name("declaration").unwrap_or(child),
            "decorated_definition" => child.child_by_field_name("definition").unwrap_or(child),
            _ => child,
        };
        is_test |= node.kind() == "mod_item"
            && node
                .child_by_field_name("name")
                .is_some_and(|name| &source[name.byte_range()] == "tests");
        is_test |= language == "java" && source[child.byte_range()].starts_with("@Test");
        out.push(ChunkBoundary {
            start,
            scope: scope.map(str::to_owned),
            is_test,
            ..Default::default()
        });
        if matches!(
            node.kind(),
            "impl_item"
                | "mod_item"
                | "class_definition"
                | "class_declaration"
                | "interface_declaration"
        ) {
            if let Some(body) = node.child_by_field_name("body") {
                let header = source[node.start_byte()..body.start_byte()].trim();
                let mut children = Vec::new();
                collect_definitions(body, source, language, Some(header), is_test, &mut children);
                if node.byte_range().len() > DESIRED_CHUNK_LENGTH_CHARS
                    || children.iter().any(|b| b.is_test != is_test)
                {
                    out.extend(children);
                }
            }
        }
    }
}

fn chunk_with_tree_sitter(
    source: &str,
    file_path: &str,
    language: &str,
) -> Option<Vec<ChunkBoundary>> {
    let mut parser = Parser::new();
    parser
        .set_language(&parser_language(file_path, language)?)
        .ok()?;
    let tree = parser.parse(source, None)?;
    let mut boundaries = Vec::new();
    collect_definitions(
        tree.root_node(),
        source,
        language,
        None,
        false,
        &mut boundaries,
    );
    let first = boundaries.first_mut()?;
    if first.is_test && !source[..first.start].trim().is_empty() {
        boundaries.insert(0, ChunkBoundary::default());
    } else {
        first.start = 0;
    }
    let mut end = source.len();
    for boundary in boundaries.iter_mut().rev() {
        boundary.end = end;
        end = boundary.start;
    }
    Some(merge_adjacent_chunks(boundaries))
}

fn merge_adjacent_chunks(chunks: Vec<ChunkBoundary>) -> Vec<ChunkBoundary> {
    let mut merged: Vec<ChunkBoundary> = Vec::new();
    for chunk in chunks {
        if let Some(prev) = merged.last_mut() {
            // Keep split members independently reusable after edits to their siblings.
            if prev.scope.is_none()
                && chunk.scope.is_none()
                && prev.is_test == chunk.is_test
                && chunk.end - prev.start <= DESIRED_CHUNK_LENGTH_CHARS
            {
                prev.end = chunk.end;
                continue;
            }
        }
        merged.push(chunk);
    }
    merged
}

fn chunk_lines(source: &str) -> Vec<ChunkBoundary> {
    let mut start = 0;
    merge_adjacent_chunks(
        source
            .split_inclusive('\n')
            .map(|line| {
                let end = start + line.len();
                let boundary = ChunkBoundary {
                    start,
                    end,
                    ..Default::default()
                };
                start = end;
                boundary
            })
            .collect(),
    )
}

pub fn chunk_source(source: &str, file_path: &str, language: Option<&str>) -> Vec<Chunk> {
    if source.trim().is_empty() {
        return Vec::new();
    }
    let boundaries = language
        .and_then(|lang| chunk_with_tree_sitter(source, file_path, lang))
        .unwrap_or_else(|| chunk_lines(source));
    let mut line = 1;
    boundaries
        .into_iter()
        .map(|boundary| {
            let text = &source[boundary.start..boundary.end];
            let start_line = line;
            line += text.matches('\n').count();
            Chunk {
                content: text.to_owned(),
                file_path: file_path.to_owned(),
                language: language.map(str::to_owned),
                start_line,
                end_line: line - usize::from(text.ends_with('\n')),
                scope: boundary.scope,
                is_test: boundary.is_test,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tsx_and_plain_typescript_use_distinct_syntax() {
        for (path, expression) in [
            ("card.TSX", "<div>Hello</div>"),
            ("card.ts", "<string>value"),
        ] {
            let padding = "x".repeat(DESIRED_CHUNK_LENGTH_CHARS);
            let source = format!(
                "export function Card(value: unknown) {{ /*{padding}*/ return {expression}; }}\n\
                 export function Footer() {{}}\n"
            );
            let mut parser = Parser::new();
            parser
                .set_language(&parser_language(path, "typescript").unwrap())
                .unwrap();
            assert!(
                !parser.parse(&source, None).unwrap().root_node().has_error(),
                "{path}"
            );
            let chunks = chunk_source(&source, path, Some("typescript"));
            assert!(chunks
                .iter()
                .all(|c| c.language.as_deref() == Some("typescript")));
            assert_eq!(chunks.len(), 2);
            assert!(chunks[1].content.starts_with("export function Footer"));
        }
    }

    #[test]
    fn test_rust_tree_sitter_chunking_small() {
        let source = r#"
use std::collections::HashMap;

fn foo() {
    println!("foo");
}

struct MyStruct {
    field: i32,
}
"#;
        let chunks = chunk_source(source, "test.rs", Some("rust"));
        assert!(!chunks.is_empty());
        let all_content: String = chunks.iter().map(|c| c.content.as_str()).collect();
        assert!(all_content.contains("fn foo"));
        assert!(all_content.contains("struct MyStruct"));
        assert!(all_content.contains("use std::collections"));
    }

    #[test]
    fn test_rust_tree_sitter_splits_large() {
        let long_body = "    let x = 1;\n".repeat(100);
        let source = format!(
            "fn foo() {{\n{long_body}}}\n\nfn bar() {{\n{long_body}}}\n\nfn baz() {{\n{long_body}}}\n"
        );
        let chunks = chunk_source(&source, "test.rs", Some("rust"));
        assert!(
            chunks.len() >= 2,
            "large source should split: got {} chunks",
            chunks.len()
        );
    }

    #[test]
    fn test_python_tree_sitter_chunking() {
        let long_body = "    x = 1\n".repeat(100);
        let source =
            format!("import os\n\nclass MyClass:\n{long_body}\ndef standalone():\n{long_body}\n");
        let chunks = chunk_source(&source, "test.py", Some("python"));
        assert!(
            chunks.len() >= 2,
            "large python source should split: got {} chunks",
            chunks.len()
        );
        let all_content: String = chunks.iter().map(|c| c.content.as_str()).collect();
        assert!(all_content.contains("class MyClass"));
        assert!(all_content.contains("def standalone"));
    }

    #[test]
    fn test_fallback_for_unknown_language() {
        let source = "line1\nline2\nline3\n";
        let chunks = chunk_source(source, "test.xyz", None);
        assert!(!chunks.is_empty());
    }

    #[test]
    fn test_javascript_tree_sitter_chunking() {
        let source = r#"
const x = require('something');

function hello() {
    console.log("hello");
}

class Greeter {
    greet() {
        return "hi";
    }
}
"#;
        let chunks = chunk_source(source, "test.js", Some("javascript"));
        assert!(!chunks.is_empty());
        let all_content: String = chunks.iter().map(|c| c.content.as_str()).collect();
        assert!(all_content.contains("function hello"));
        assert!(all_content.contains("class Greeter"));
    }

    #[test]
    fn test_go_tree_sitter_chunking() {
        let source = r#"
package main

import "fmt"

func main() {
    fmt.Println("hello")
}

func helper() int {
    return 42
}
"#;
        let chunks = chunk_source(source, "test.go", Some("go"));
        assert!(!chunks.is_empty());
        let all_content: String = chunks.iter().map(|c| c.content.as_str()).collect();
        assert!(all_content.contains("func main"));
        assert!(all_content.contains("func helper"));
    }

    #[test]
    fn test_kotlin_tree_sitter_chunking_small() {
        let source = r#"
package com.example

import kotlin.collections.List

class Foo {
    fun bar() = 42
}

object Singleton {
    val x: Int = 1
}

fun topLevel(): String = "hi"

typealias Name = String
"#;
        let chunks = chunk_source(source, "Foo.kt", Some("kotlin"));
        assert!(!chunks.is_empty());
        let all_content: String = chunks.iter().map(|c| c.content.as_str()).collect();
        assert!(all_content.contains("class Foo"));
        assert!(all_content.contains("object Singleton"));
        assert!(all_content.contains("fun topLevel"));
        assert!(all_content.contains("typealias Name"));
    }

    #[test]
    fn test_kotlin_tree_sitter_uses_definition_boundaries() {
        let body = "    val x = 1\n".repeat(80);
        let source =
            format!("class A {{\n{body}}}\n\nclass B {{\n{body}}}\n\nclass C {{\n{body}}}\n");
        let chunks = chunk_source(&source, "Big.kt", Some("kotlin"));
        assert!(
            chunks.len() >= 3,
            "large kotlin source should split by class: got {} chunks",
            chunks.len()
        );
        assert!(chunks[0].content.contains("class A"));
        assert!(
            !chunks[0].content.contains("class B"),
            "first chunk should end at the next top-level definition"
        );
        assert!(chunks[1].content.trim_start().starts_with("class B"));
    }

    #[test]
    fn test_ruby_tree_sitter_chunking() {
        let source = r#"
class Greeter
  def initialize(name)
    @name = name
  end

  def hello
    "Hello, #{@name}!"
  end
end

module Utils
  def self.upcase(s)
    s.upcase
  end
end

def standalone
  42
end
"#;
        let chunks = chunk_source(source, "test.rb", Some("ruby"));
        assert!(!chunks.is_empty());
        let all_content: String = chunks.iter().map(|c| c.content.as_str()).collect();
        assert!(all_content.contains("class Greeter"));
        assert!(all_content.contains("module Utils"));
        assert!(all_content.contains("def standalone"));
    }

    #[test]
    fn test_php_tree_sitter_chunking() {
        let source = r#"<?php
namespace App\Controller;

class UserController {
    public function index() {
        return 'list users';
    }

    public function show(int $id) {
        return "user $id";
    }
}

function helper() {
    return 1;
}
"#;
        let chunks = chunk_source(source, "test.php", Some("php"));
        assert!(!chunks.is_empty());
        let all_content: String = chunks.iter().map(|c| c.content.as_str()).collect();
        assert!(all_content.contains("class UserController"));
        assert!(all_content.contains("function helper"));
    }

    #[test]
    fn test_swift_tree_sitter_chunking() {
        let source = r#"
import Foundation

struct User {
    let name: String
    let age: Int
}

class Greeter {
    func hello(to user: User) -> String {
        return "Hello, \(user.name)"
    }
}

func standalone() -> Int {
    return 42
}
"#;
        let chunks = chunk_source(source, "test.swift", Some("swift"));
        assert!(!chunks.is_empty());
        let all_content: String = chunks.iter().map(|c| c.content.as_str()).collect();
        assert!(all_content.contains("struct User"));
        assert!(all_content.contains("class Greeter"));
        assert!(all_content.contains("func standalone"));
    }

    #[test]
    fn scoped_test_helpers_and_standalone_attributes_preserve_source() {
        let source = format!("fn prod() {{}}\n#[cfg(test)]\nmod helpers {{\nfn helper() {{ /* {} */ }}\n}}\n#[test]\nfn check() {{}}\nfn live() {{}}\n", "α".repeat(1600));
        let chunks = chunk_source(&source, "lib.rs", Some("rust"));
        assert_eq!(
            chunks
                .iter()
                .map(|c| c.content.as_str())
                .collect::<String>(),
            source
        );
        let helper = chunks
            .iter()
            .find(|c| c.content.contains("fn helper"))
            .unwrap();
        assert_eq!(helper.scope.as_deref(), Some("mod helpers"));
        assert!(helper.is_test);
        assert_eq!(helper.start_line, 4);
        assert!(chunks
            .iter()
            .any(|c| c.content.contains("fn check") && c.is_test));
        assert!(!chunks.first().unwrap().is_test && !chunks.last().unwrap().is_test);
    }
}
