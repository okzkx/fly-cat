use crate::model::{
    ConnectionCheckResult, ConnectionValidation, KnowledgeBaseNode, KnowledgeBaseSpace, UserInfo,
};
#[cfg(test)]
use crate::model::{SelectedSyncScope, SyncSourceDocument};

pub fn e2e_fixtures_enabled() -> bool {
    matches!(
        std::env::var("FLYCAT_E2E_FIXTURES").ok().as_deref(),
        Some("1") | Some("true") | Some("TRUE") | Some("yes") | Some("YES")
    )
}

pub fn e2e_fixture_user() -> UserInfo {
    UserInfo {
        name: "E2E Fixture User".into(),
        avatar: None,
        email: Some("fixture@example.com".into()),
        user_id: Some("ou_fixture".into()),
    }
}

pub fn e2e_fixture_spaces() -> Vec<KnowledgeBaseSpace> {
    vec![
        KnowledgeBaseSpace {
            id: "kb-eng".into(),
            name: "研发知识库".into(),
            selected: true,
        },
        KnowledgeBaseSpace {
            id: "kb-product".into(),
            name: "产品知识库".into(),
            selected: false,
        },
        KnowledgeBaseSpace {
            id: "kb-ops".into(),
            name: "运维知识库".into(),
            selected: false,
        },
    ]
}

pub fn e2e_fixture_connection_check() -> ConnectionCheckResult {
    ConnectionCheckResult {
        user: Some(e2e_fixture_user()),
        spaces: e2e_fixture_spaces(),
        validation: ConnectionValidation {
            status: "connected-with-spaces".into(),
            usable: true,
            message: "E2E fixture mode enabled.".into(),
            diagnostics: Some("fixture runtime".into()),
            spaces_loaded: true,
        },
    }
}

fn clone_collapsed_nodes(nodes: &[KnowledgeBaseNode]) -> Vec<KnowledgeBaseNode> {
    nodes
        .iter()
        .map(|node| KnowledgeBaseNode {
            key: node.key.clone(),
            kind: node.kind.clone(),
            space_id: node.space_id.clone(),
            space_name: node.space_name.clone(),
            title: node.title.clone(),
            display_path: node.display_path.clone(),
            node_token: node.node_token.clone(),
            document_id: node.document_id.clone(),
            path_segments: node.path_segments.clone(),
            wiki_list_version: node.wiki_list_version.clone(),
            has_children: node.has_children,
            is_expandable: node.is_expandable,
            obj_type: node.obj_type.clone(),
            local_only_not_on_remote: node.local_only_not_on_remote,
            children: vec![],
        })
        .collect()
}

fn find_tree_node_by_token<'a>(
    nodes: &'a [KnowledgeBaseNode],
    node_token: &str,
) -> Option<&'a KnowledgeBaseNode> {
    let mut stack = nodes.iter().collect::<Vec<_>>();
    while let Some(node) = stack.pop() {
        if node.node_token == node_token {
            return Some(node);
        }
        stack.extend(node.children.iter());
    }
    None
}

pub fn fixture_space_tree(space_id: &str) -> Vec<KnowledgeBaseNode> {
    match space_id {
        "kb-eng" => vec![KnowledgeBaseNode {
            key: "folder:kb-eng:eng-guides".into(),
            kind: "folder".into(),
            space_id: "kb-eng".into(),
            space_name: "研发知识库".into(),
            title: "研发规范".into(),
            display_path: "研发知识库 / 研发规范".into(),
            node_token: "eng-guides".into(),
            document_id: None,
            path_segments: vec!["研发规范".into()],
            wiki_list_version: String::new(),
            has_children: true,
            is_expandable: true,
            obj_type: "folder".into(),
            local_only_not_on_remote: false,
            children: vec![
                KnowledgeBaseNode {
                    key: "document:kb-eng:doc-eng-api".into(),
                    kind: "document".into(),
                    space_id: "kb-eng".into(),
                    space_name: "研发知识库".into(),
                    title: "研发API概览".into(),
                    display_path: "研发知识库 / 研发规范 / 研发API概览".into(),
                    node_token: "node-doc-eng-api".into(),
                    document_id: Some("doc-eng-api".into()),
                    path_segments: vec!["研发规范".into(), "研发API概览".into()],
                    wiki_list_version: "12".into(),
                    has_children: false,
                    is_expandable: false,
                    obj_type: "docx".into(),
                    local_only_not_on_remote: false,
                    children: vec![],
                },
                KnowledgeBaseNode {
                    key: "document:kb-eng:doc-eng-architecture".into(),
                    kind: "document".into(),
                    space_id: "kb-eng".into(),
                    space_name: "研发知识库".into(),
                    title: "研发架构设计".into(),
                    display_path: "研发知识库 / 研发规范 / 研发架构设计".into(),
                    node_token: "node-doc-eng-architecture".into(),
                    document_id: Some("doc-eng-architecture".into()),
                    path_segments: vec!["研发规范".into(), "研发架构设计".into()],
                    wiki_list_version: "8".into(),
                    has_children: false,
                    is_expandable: false,
                    obj_type: "docx".into(),
                    local_only_not_on_remote: false,
                    children: vec![],
                },
            ],
        }],
        "kb-product" => vec![KnowledgeBaseNode {
            key: "folder:kb-product:product-library".into(),
            kind: "folder".into(),
            space_id: "kb-product".into(),
            space_name: "产品知识库".into(),
            title: "方案库".into(),
            display_path: "产品知识库 / 方案库".into(),
            node_token: "product-library".into(),
            document_id: None,
            path_segments: vec!["方案库".into()],
            wiki_list_version: String::new(),
            has_children: true,
            is_expandable: true,
            obj_type: "folder".into(),
            local_only_not_on_remote: false,
            children: vec![
                KnowledgeBaseNode {
                    key: "document:kb-product:doc-product-overview".into(),
                    kind: "document".into(),
                    space_id: "kb-product".into(),
                    space_name: "产品知识库".into(),
                    title: "Product Overview".into(),
                    display_path: "产品知识库 / 方案库 / Product Overview".into(),
                    node_token: "node-doc-product-overview".into(),
                    document_id: Some("doc-product-overview".into()),
                    path_segments: vec!["方案库".into(), "Product Overview".into()],
                    wiki_list_version: "3".into(),
                    has_children: false,
                    is_expandable: false,
                    obj_type: "docx".into(),
                    local_only_not_on_remote: false,
                    children: vec![],
                },
                KnowledgeBaseNode {
                    key: "document:kb-product:doc-product-roadmap".into(),
                    kind: "document".into(),
                    space_id: "kb-product".into(),
                    space_name: "产品知识库".into(),
                    title: "产品方案总览".into(),
                    display_path: "产品知识库 / 方案库 / 产品方案总览".into(),
                    node_token: "node-doc-product-roadmap".into(),
                    document_id: Some("doc-product-roadmap".into()),
                    path_segments: vec!["方案库".into(), "产品方案总览".into()],
                    wiki_list_version: "5".into(),
                    has_children: true,
                    is_expandable: true,
                    obj_type: "docx".into(),
                    local_only_not_on_remote: false,
                    children: vec![
                        KnowledgeBaseNode {
                            key: "document:kb-product:doc-product-h1".into(),
                            kind: "document".into(),
                            space_id: "kb-product".into(),
                            space_name: "产品知识库".into(),
                            title: "2026 H1 路线图".into(),
                            display_path: "产品知识库 / 方案库 / 产品方案总览 / 2026 H1 路线图"
                                .into(),
                            node_token: "node-doc-product-h1".into(),
                            document_id: Some("doc-product-h1".into()),
                            path_segments: vec![
                                "方案库".into(),
                                "产品方案总览".into(),
                                "2026 H1 路线图".into(),
                            ],
                            wiki_list_version: "2".into(),
                            has_children: false,
                            is_expandable: false,
                            obj_type: "docx".into(),
                            local_only_not_on_remote: false,
                            children: vec![],
                        },
                        KnowledgeBaseNode {
                            key: "bitable:kb-product:node-bitable-product-demand-pool".into(),
                            kind: "bitable".into(),
                            space_id: "kb-product".into(),
                            space_name: "产品知识库".into(),
                            title: "需求池".into(),
                            display_path: "产品知识库 / 方案库 / 产品方案总览 / 需求池".into(),
                            node_token: "node-bitable-product-demand-pool".into(),
                            document_id: Some("bitable-product-demand-pool".into()),
                            path_segments: vec![
                                "方案库".into(),
                                "产品方案总览".into(),
                                "需求池".into(),
                            ],
                            wiki_list_version: "1".into(),
                            has_children: false,
                            is_expandable: false,
                            obj_type: "bitable".into(),
                            local_only_not_on_remote: false,
                            children: vec![],
                        },
                    ],
                },
            ],
        }],
        "kb-ops" => vec![KnowledgeBaseNode {
            key: "folder:kb-ops:ops-runbooks".into(),
            kind: "folder".into(),
            space_id: "kb-ops".into(),
            space_name: "运维知识库".into(),
            title: "应急手册".into(),
            display_path: "运维知识库 / 应急手册".into(),
            node_token: "ops-runbooks".into(),
            document_id: None,
            path_segments: vec!["应急手册".into()],
            wiki_list_version: String::new(),
            has_children: true,
            is_expandable: true,
            obj_type: "folder".into(),
            local_only_not_on_remote: false,
            children: vec![KnowledgeBaseNode {
                key: "bitable:kb-ops:node-sheet-ops-roster".into(),
                kind: "bitable".into(),
                space_id: "kb-ops".into(),
                space_name: "运维知识库".into(),
                title: "值班排班表".into(),
                display_path: "运维知识库 / 应急手册 / 值班排班表".into(),
                node_token: "node-sheet-ops-roster".into(),
                document_id: Some("sheet-ops-roster".into()),
                path_segments: vec!["应急手册".into(), "值班排班表".into()],
                wiki_list_version: "4".into(),
                has_children: false,
                is_expandable: false,
                obj_type: "sheet".into(),
                local_only_not_on_remote: false,
                children: vec![],
            }],
        }],
        _ => vec![],
    }
}

pub fn fixture_space_nodes(
    space_id: &str,
    parent_node_token: Option<&str>,
) -> Vec<KnowledgeBaseNode> {
    let full_tree = fixture_space_tree(space_id);
    match parent_node_token {
        None => clone_collapsed_nodes(&full_tree),
        Some(token) => find_tree_node_by_token(&full_tree, token)
            .map(|node| clone_collapsed_nodes(&node.children))
            .unwrap_or_default(),
    }
}

#[cfg(test)]
pub fn collect_fixture_documents_from_nodes(
    nodes: &[KnowledgeBaseNode],
    out: &mut Vec<SyncSourceDocument>,
) {
    for node in nodes {
        if node.kind == "document" || node.kind == "bitable" {
            if let Some(doc_id) = node.document_id.as_ref() {
                out.push(SyncSourceDocument {
                    document_id: doc_id.clone(),
                    space_id: node.space_id.clone(),
                    space_name: node.space_name.clone(),
                    node_token: node.node_token.clone(),
                    title: node.title.clone(),
                    version: if node.wiki_list_version.is_empty() {
                        "v1".into()
                    } else {
                        node.wiki_list_version.clone()
                    },
                    update_time: "2026-03-27T11:00:00Z".into(),
                    path_segments: node.path_segments.clone(),
                    source_path: format!(
                        "{}/{}",
                        node.space_name,
                        node.path_segments.join("/")
                    ),
                    obj_type: if node.obj_type.is_empty() {
                        if node.kind == "bitable" {
                            "bitable".into()
                        } else {
                            "docx".into()
                        }
                    } else {
                        node.obj_type.clone()
                    },
                    cleanup_local_only: false,
                });
            }
        }
        collect_fixture_documents_from_nodes(&node.children, out);
    }
}

#[cfg(test)]
pub fn fixture_documents_for_sources(
    selected_sources: &[SelectedSyncScope],
) -> Vec<SyncSourceDocument> {
    let mut out = Vec::new();
    for scope in selected_sources {
        let tree = fixture_space_tree(&scope.space_id);
        match scope.kind.as_str() {
            "space" => collect_fixture_documents_from_nodes(&tree, &mut out),
            "folder" => {
                if let Some(token) = scope.node_token.as_deref() {
                    if let Some(node) = find_tree_node_by_token(&tree, token) {
                        collect_fixture_documents_from_nodes(&node.children, &mut out);
                    }
                }
            }
            "document" | "bitable" => {
                if let Some(token) = scope.node_token.as_deref() {
                    if let Some(node) = find_tree_node_by_token(&tree, token) {
                        collect_fixture_documents_from_nodes(std::slice::from_ref(node), &mut out);
                    }
                }
            }
            _ => {}
        }
    }
    out
}
