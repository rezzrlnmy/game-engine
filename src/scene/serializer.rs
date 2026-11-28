use crate::math::{Mat4, Transform2D, Transform3D, Vec2, Vec3};
use crate::scene::node::NodeId;
use crate::scene::reflect::PropValue;
use crate::scene::registry::NodeRegistry;
use crate::scene::tree::{NodeEntry, SceneTree};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SerializedNode {
    pub id: u64,
    pub name: String,
    pub class_name: String,
    pub parent: Option<u64>,
    pub children: Vec<u64>,
    pub position: Vec2,
    pub rotation: f32,
    pub scale: Vec2,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position_3d: Option<Vec3>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_3d: Option<Vec3>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale_3d: Option<Vec3>,
    pub z_index: i32,
    pub is_visible: bool,
    pub is_active: bool,
    pub is_readied: bool,
    pub properties: BTreeMap<String, PropValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SerializedScene {
    pub version: u32,
    pub root: Option<u64>,
    pub next_id: u64,
    pub nodes: Vec<SerializedNode>,
}

pub struct SceneSerializer;

impl SceneSerializer {
    pub fn save_to_string(tree: &SceneTree) -> Result<String, String> {
        let mut serialized_nodes = Vec::with_capacity(tree.node_count());

        let mut visited = HashSet::new();
        let tree_order = tree.get_tree_order();
        let mut all_ids = Vec::new();
        for id in tree_order {
            visited.insert(id);
            all_ids.push(id);
        }
        for (&id, _) in tree.nodes() {
            if visited.insert(id) {
                all_ids.push(id);
            }
        }

        for id in all_ids {
            let entry = match tree.get_entry(id) {
                Some(e) => e,
                None => continue,
            };

            let node_ref = entry.node.borrow();
            let (class_name, properties) = if let Some(reflect) = node_ref.as_reflect() {
                let mut map = BTreeMap::new();
                for (name, _, val) in reflect.get_properties() {
                    map.insert(name.to_string(), val);
                }
                (reflect.class_name().to_string(), map)
            } else {
                ("Unknown".to_string(), BTreeMap::new())
            };

            let has_3d_tf = entry.local_transform_3d != Transform3D::IDENTITY;
            serialized_nodes.push(SerializedNode {
                id: entry.id.0,
                name: entry.name.clone(),
                class_name,
                parent: entry.parent.map(|p| p.0),
                children: entry.children.iter().map(|c| c.0).collect(),
                position: entry.local_transform.origin,
                rotation: entry.local_transform.rotation,
                scale: entry.local_transform.scale,
                position_3d: if has_3d_tf {
                    Some(entry.local_transform_3d.position)
                } else {
                    None
                },
                rotation_3d: if has_3d_tf {
                    Some(entry.local_transform_3d.rotation)
                } else {
                    None
                },
                scale_3d: if has_3d_tf {
                    Some(entry.local_transform_3d.scale)
                } else {
                    None
                },
                z_index: entry.z_index,
                is_visible: entry.is_visible,
                is_active: entry.is_active,
                is_readied: entry.is_readied,
                properties,
            });
        }

        let scene = SerializedScene {
            version: 1,
            root: tree.root_id().map(|r| r.0),
            next_id: tree.next_id(),
            nodes: serialized_nodes,
        };

        serde_json::to_string_pretty(&scene).map_err(|e| format!("Serialization error: {}", e))
    }

    pub fn load_from_string(json: &str) -> Result<SceneTree, String> {
        let registry = NodeRegistry::new();
        Self::load_from_string_with_registry(json, &registry)
    }

    pub fn load_from_string_with_registry(
        json: &str,
        registry: &NodeRegistry,
    ) -> Result<SceneTree, String> {
        let scene: SerializedScene =
            serde_json::from_str(json).map_err(|e| format!("Deserialization error: {}", e))?;

        // 1. Validate NodeIds and hierarchy
        let mut id_set = HashSet::new();
        for node in &scene.nodes {
            if !id_set.insert(node.id) {
                return Err(format!("Duplicate NodeId({}) found in scene JSON", node.id));
            }
        }

        if let Some(root_id) = scene.root {
            if !id_set.contains(&root_id) {
                return Err(format!("Root NodeId({}) not found in scene nodes", root_id));
            }
        }

        for node in &scene.nodes {
            if let Some(parent_id) = node.parent {
                if !id_set.contains(&parent_id) {
                    return Err(format!(
                        "Node '{}' (id {}) references non-existent parent id {}",
                        node.name, node.id, parent_id
                    ));
                }
            }
            for &child_id in &node.children {
                if !id_set.contains(&child_id) {
                    return Err(format!(
                        "Node '{}' (id {}) references non-existent child id {}",
                        node.name, node.id, child_id
                    ));
                }
            }
        }

        // 2. Instantiate and populate nodes
        let mut nodes = HashMap::new();
        for node_data in scene.nodes {
            let mut boxed_node = registry
                .create(&node_data.class_name, &node_data.name)
                .ok_or_else(|| {
                    format!(
                        "Cannot instantiate node '{}': class '{}' not registered in NodeRegistry",
                        node_data.name, node_data.class_name
                    )
                })?;

            if let Some(reflect) = boxed_node.as_reflect_mut() {
                for (prop_name, prop_val) in node_data.properties {
                    reflect.set_property(&prop_name, prop_val)?;
                }
            }

            let entry = NodeEntry {
                id: NodeId(node_data.id),
                name: node_data.name,
                parent: node_data.parent.map(NodeId),
                children: node_data.children.into_iter().map(NodeId).collect(),
                local_transform: Transform2D::from_prs(
                    node_data.position,
                    node_data.rotation,
                    node_data.scale,
                ),
                global_transform: Transform2D::IDENTITY,
                local_transform_3d: Transform3D::from_prs(
                    node_data.position_3d.unwrap_or(Vec3::ZERO),
                    node_data.rotation_3d.unwrap_or(Vec3::ZERO),
                    node_data.scale_3d.unwrap_or(Vec3::ONE),
                ),
                global_matrix_3d: Mat4::IDENTITY,
                z_index: node_data.z_index,
                is_visible: node_data.is_visible,
                is_active: node_data.is_active,
                is_readied: node_data.is_readied,
                node: Rc::new(RefCell::new(boxed_node)),
            };

            nodes.insert(NodeId(node_data.id), entry);
        }

        let max_id = id_set.into_iter().max().unwrap_or(0);
        let next_id = scene.next_id.max(max_id + 1);

        let mut tree = SceneTree::from_parts(next_id, scene.root.map(NodeId), nodes);
        tree.update_transforms();
        Ok(tree)
    }
}
