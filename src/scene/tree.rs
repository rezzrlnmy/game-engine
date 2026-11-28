use super::node::{Node, NodeContext, NodeId};
use super::path::NodePath;
use crate::core::{SignalBus, Time};
use crate::input::{InputEvent, InputMap};
use crate::math::{Mat4, Transform2D, Transform3D, Vec2, Vec3};
use crate::nodes::{Camera3D, DirectionalLight3D, PointLight3D, Water3D};
use crate::render::Canvas;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub struct NodeEntry {
    pub id: NodeId,
    pub name: String,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub local_transform: Transform2D,
    pub global_transform: Transform2D,
    pub local_transform_3d: Transform3D,
    pub global_matrix_3d: Mat4,
    pub z_index: i32,
    pub is_visible: bool,
    pub is_active: bool,
    pub is_readied: bool,
    pub node: Rc<RefCell<dyn Node>>,
}

pub struct SceneTree {
    next_id: u64,
    root: Option<NodeId>,
    nodes: HashMap<NodeId, NodeEntry>,
    pending_free: Vec<NodeId>,
}

impl Default for SceneTree {
    fn default() -> Self {
        Self {
            next_id: 1,
            root: None,
            nodes: HashMap::new(),
            pending_free: Vec::new(),
        }
    }
}

impl SceneTree {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_parts(
        next_id: u64,
        root: Option<NodeId>,
        nodes: HashMap<NodeId, NodeEntry>,
    ) -> Self {
        Self {
            next_id,
            root,
            nodes,
            pending_free: Vec::new(),
        }
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn nodes(&self) -> &HashMap<NodeId, NodeEntry> {
        &self.nodes
    }

    pub fn nodes_mut(&mut self) -> &mut HashMap<NodeId, NodeEntry> {
        &mut self.nodes
    }

    pub fn get_entry(&self, id: NodeId) -> Option<&NodeEntry> {
        self.nodes.get(&id)
    }

    pub fn get_entry_mut(&mut self, id: NodeId) -> Option<&mut NodeEntry> {
        self.nodes.get_mut(&id)
    }

    pub fn next_id(&self) -> u64 {
        self.next_id
    }

    pub fn set_root<N: Node + 'static>(&mut self, node: N) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;

        let name = node.name().to_string();
        let entry = NodeEntry {
            id,
            name,
            parent: None,
            children: Vec::new(),
            local_transform: Transform2D::IDENTITY,
            global_transform: Transform2D::IDENTITY,
            local_transform_3d: Transform3D::IDENTITY,
            global_matrix_3d: Mat4::IDENTITY,
            z_index: 0,
            is_visible: true,
            is_active: true,
            is_readied: false,
            node: Rc::new(RefCell::new(node)),
        };

        self.nodes.insert(id, entry);
        self.root = Some(id);
        id
    }

    pub fn root_id(&self) -> Option<NodeId> {
        self.root
    }

    pub fn add_child<N: Node + 'static>(&mut self, parent_id: NodeId, node: N) -> Option<NodeId> {
        if !self.nodes.contains_key(&parent_id) {
            return None;
        }

        let child_id = NodeId(self.next_id);
        self.next_id += 1;

        let name = node.name().to_string();
        let entry = NodeEntry {
            id: child_id,
            name,
            parent: Some(parent_id),
            children: Vec::new(),
            local_transform: Transform2D::IDENTITY,
            global_transform: Transform2D::IDENTITY,
            local_transform_3d: Transform3D::IDENTITY,
            global_matrix_3d: Mat4::IDENTITY,
            z_index: 0,
            is_visible: true,
            is_active: true,
            is_readied: false,
            node: Rc::new(RefCell::new(node)),
        };

        self.nodes.insert(child_id, entry);

        if let Some(parent) = self.nodes.get_mut(&parent_id) {
            parent.children.push(child_id);
        }

        Some(child_id)
    }

    pub fn get_position(&self, id: NodeId) -> Vec2 {
        self.nodes
            .get(&id)
            .map(|n| n.local_transform.origin)
            .unwrap_or(Vec2::ZERO)
    }

    pub fn set_position(&mut self, id: NodeId, pos: Vec2) {
        if let Some(entry) = self.nodes.get_mut(&id) {
            entry.local_transform.origin = pos;
        }
    }

    pub fn get_rotation(&self, id: NodeId) -> f32 {
        self.nodes
            .get(&id)
            .map(|n| n.local_transform.rotation)
            .unwrap_or(0.0)
    }

    pub fn set_rotation(&mut self, id: NodeId, radians: f32) {
        if let Some(entry) = self.nodes.get_mut(&id) {
            entry.local_transform.rotation = radians;
        }
    }

    pub fn get_scale(&self, id: NodeId) -> Vec2 {
        self.nodes
            .get(&id)
            .map(|n| n.local_transform.scale)
            .unwrap_or(Vec2::ONE)
    }

    pub fn set_scale(&mut self, id: NodeId, scale: Vec2) {
        if let Some(entry) = self.nodes.get_mut(&id) {
            entry.local_transform.scale = scale;
        }
    }

    pub fn get_global_position(&self, id: NodeId) -> Vec2 {
        self.nodes
            .get(&id)
            .map(|n| n.global_transform.origin)
            .unwrap_or(Vec2::ZERO)
    }

    pub fn get_global_transform(&self, id: NodeId) -> Transform2D {
        self.nodes
            .get(&id)
            .map(|n| n.global_transform)
            .unwrap_or(Transform2D::IDENTITY)
    }

    pub fn get_position_3d(&self, id: NodeId) -> Vec3 {
        self.nodes
            .get(&id)
            .map(|n| n.local_transform_3d.position)
            .unwrap_or(Vec3::ZERO)
    }

    pub fn set_position_3d(&mut self, id: NodeId, pos: Vec3) {
        if let Some(entry) = self.nodes.get_mut(&id) {
            entry.local_transform_3d.position = pos;
        }
    }

    pub fn get_rotation_3d(&self, id: NodeId) -> Vec3 {
        self.nodes
            .get(&id)
            .map(|n| n.local_transform_3d.rotation)
            .unwrap_or(Vec3::ZERO)
    }

    pub fn set_rotation_3d(&mut self, id: NodeId, rot_rad: Vec3) {
        if let Some(entry) = self.nodes.get_mut(&id) {
            entry.local_transform_3d.rotation = rot_rad;
        }
    }

    pub fn get_scale_3d(&self, id: NodeId) -> Vec3 {
        self.nodes
            .get(&id)
            .map(|n| n.local_transform_3d.scale)
            .unwrap_or(Vec3::ONE)
    }

    pub fn set_scale_3d(&mut self, id: NodeId, scale: Vec3) {
        if let Some(entry) = self.nodes.get_mut(&id) {
            entry.local_transform_3d.scale = scale;
        }
    }

    pub fn get_transform_3d(&self, id: NodeId) -> Transform3D {
        self.nodes
            .get(&id)
            .map(|n| n.local_transform_3d)
            .unwrap_or(Transform3D::IDENTITY)
    }

    pub fn set_transform_3d(&mut self, id: NodeId, tf: Transform3D) {
        if let Some(entry) = self.nodes.get_mut(&id) {
            entry.local_transform_3d = tf;
        }
    }

    pub fn get_global_matrix_3d(&self, id: NodeId) -> Mat4 {
        self.nodes
            .get(&id)
            .map(|n| n.global_matrix_3d)
            .unwrap_or(Mat4::IDENTITY)
    }

    pub fn get_global_position_3d(&self, id: NodeId) -> Vec3 {
        self.nodes
            .get(&id)
            .map(|n| n.global_matrix_3d.translation())
            .unwrap_or(Vec3::ZERO)
    }

    pub fn set_z_index(&mut self, id: NodeId, z: i32) {
        if let Some(entry) = self.nodes.get_mut(&id) {
            entry.z_index = z;
        }
    }

    pub fn get_z_index(&self, id: NodeId) -> i32 {
        self.nodes.get(&id).map(|n| n.z_index).unwrap_or(0)
    }

    pub fn set_visible(&mut self, id: NodeId, visible: bool) {
        if let Some(entry) = self.nodes.get_mut(&id) {
            entry.is_visible = visible;
        }
    }

    pub fn is_visible(&self, id: NodeId) -> bool {
        self.nodes.get(&id).map(|n| n.is_visible).unwrap_or(false)
    }

    pub fn queue_free(&mut self, id: NodeId) {
        if !self.pending_free.contains(&id) {
            self.pending_free.push(id);
        }
    }

    pub fn find_node(&self, from_id: NodeId, path_str: &str) -> Option<NodeId> {
        let path = NodePath::from_str(path_str);
        if path.is_empty() {
            return Some(from_id);
        }

        let mut current = if path.is_absolute {
            self.root?
        } else {
            from_id
        };

        for segment in &path.segments {
            match segment.as_str() {
                "." => {}
                ".." => {
                    let entry = self.nodes.get(&current)?;
                    current = entry.parent?;
                }
                "root" => {
                    current = self.root?;
                }
                name => {
                    let entry = self.nodes.get(&current)?;
                    let mut found_child = None;
                    for child_id in &entry.children {
                        if let Some(child_entry) = self.nodes.get(child_id) {
                            if child_entry.name == name {
                                found_child = Some(*child_id);
                                break;
                            }
                        }
                    }
                    current = found_child?;
                }
            }
        }

        Some(current)
    }

    pub fn update_transforms(&mut self) {
        if let Some(root_id) = self.root {
            self.propagate_transform(root_id, Transform2D::IDENTITY, Mat4::IDENTITY);
        }
    }

    fn propagate_transform(
        &mut self,
        current: NodeId,
        parent_global: Transform2D,
        parent_global_3d: Mat4,
    ) {
        let (global, global_3d, children) = if let Some(entry) = self.nodes.get_mut(&current) {
            entry.global_transform = parent_global.combine(&entry.local_transform);
            entry.global_matrix_3d = parent_global_3d * entry.local_transform_3d.to_matrix();
            (
                entry.global_transform,
                entry.global_matrix_3d,
                entry.children.clone(),
            )
        } else {
            return;
        };

        for child in children {
            self.propagate_transform(child, global, global_3d);
        }
    }

    pub fn get_tree_order(&self) -> Vec<NodeId> {
        let mut order = Vec::with_capacity(self.nodes.len());
        if let Some(root) = self.root {
            let mut stack = vec![root];
            while let Some(current) = stack.pop() {
                order.push(current);
                if let Some(entry) = self.nodes.get(&current) {
                    for child in entry.children.iter().rev() {
                        stack.push(*child);
                    }
                }
            }
        }
        order
    }

    pub fn run_ready(
        &mut self,
        input: &InputMap,
        time: &Time,
        signals: &mut SignalBus,
    ) {
        let order = self.get_tree_order();
        for id in order {
            let is_readied = self.nodes.get(&id).map(|n| n.is_readied).unwrap_or(true);
            if !is_readied {
                if let Some(entry) = self.nodes.get_mut(&id) {
                    entry.is_readied = true;
                }
                let node_rc = self.nodes.get(&id).unwrap().node.clone();
                let mut ctx = NodeContext {
                    current_id: id,
                    tree: self,
                    input,
                    time,
                    signals,
                };
                node_rc.borrow_mut().ready(&mut ctx);
            }
        }
    }

    pub fn process(
        &mut self,
        input: &InputMap,
        time: &Time,
        signals: &mut SignalBus,
        delta: f32,
    ) {
        self.update_transforms();
        self.run_ready(input, time, signals);

        let order = self.get_tree_order();
        for id in order {
            let is_active = self.nodes.get(&id).map(|n| n.is_active).unwrap_or(false);
            if is_active {
                let node_rc = self.nodes.get(&id).unwrap().node.clone();
                let mut ctx = NodeContext {
                    current_id: id,
                    tree: self,
                    input,
                    time,
                    signals,
                };
                node_rc.borrow_mut().process(&mut ctx, delta);
            }
        }

        self.flush_deferred();
    }

    pub fn physics_process(
        &mut self,
        input: &InputMap,
        time: &Time,
        signals: &mut SignalBus,
        delta: f32,
    ) {
        self.update_transforms();

        let order = self.get_tree_order();
        for id in order {
            let is_active = self.nodes.get(&id).map(|n| n.is_active).unwrap_or(false);
            if is_active {
                let node_rc = self.nodes.get(&id).unwrap().node.clone();
                let mut ctx = NodeContext {
                    current_id: id,
                    tree: self,
                    input,
                    time,
                    signals,
                };
                node_rc.borrow_mut().physics_process(&mut ctx, delta);
            }
        }

        self.flush_deferred();
    }

    pub fn draw(
        &mut self,
        input: &InputMap,
        time: &Time,
        signals: &mut SignalBus,
        canvas: &mut Canvas,
    ) {
        self.update_transforms();

        let tree_order = self.get_tree_order();
        let aspect = canvas.width as f32 / canvas.height.max(1) as f32;
        let mut active_cam_3d = None;
        let mut scene_dir_lights = Vec::new();
        let mut scene_point_lights = Vec::new();
        let mut has_scene_dir_lights = false;
        let mut has_scene_point_lights = false;

        for &id in &tree_order {
            if let Some(entry) = self.nodes.get(&id) {
                if !entry.is_visible || !entry.is_active {
                    continue;
                }
                let node_ref = entry.node.borrow();
                if active_cam_3d.is_none() {
                    if let Some(cam3d) = node_ref.as_any().downcast_ref::<Camera3D>() {
                        if cam3d.active {
                            active_cam_3d =
                                Some(cam3d.build_camera_state(&entry.global_matrix_3d, aspect));
                        }
                    }
                }
                if let Some(dl) = node_ref.as_any().downcast_ref::<DirectionalLight3D>() {
                    has_scene_dir_lights = true;
                    scene_dir_lights.push(dl.to_render_light(&entry.global_matrix_3d));
                }
                if let Some(pl) = node_ref.as_any().downcast_ref::<PointLight3D>() {
                    has_scene_point_lights = true;
                    scene_point_lights.push(pl.to_render_light(&entry.global_matrix_3d));
                }
            }
        }

        if let Some(cam_state) = active_cam_3d {
            canvas.set_camera_3d(cam_state);
        }
        if has_scene_dir_lights {
            canvas.render_3d.directional_lights = scene_dir_lights;
        }
        if has_scene_point_lights {
            canvas.render_3d.point_lights = scene_point_lights;
        }

        let mut draw_order: Vec<(NodeId, bool, i32)> = tree_order
            .into_iter()
            .filter_map(|id| {
                self.nodes.get(&id).filter(|n| n.is_visible).map(|n| {
                    let is_water = n.node.borrow().as_any().is::<Water3D>();
                    (id, is_water, n.z_index)
                })
            })
            .collect();

        // Draw opaque nodes first, then translucent Water3D surfaces; stable sort by z_index within each pass
        draw_order.sort_by_key(|&(_, is_water, z)| (is_water, z));

        for (id, _, _) in draw_order {
            let node_rc = self.nodes.get(&id).unwrap().node.clone();
            let mut ctx = NodeContext {
                current_id: id,
                tree: self,
                input,
                time,
                signals,
            };
            node_rc.borrow_mut().draw(&mut ctx, canvas);
        }
    }

    pub fn dispatch_input(
        &mut self,
        event: &InputEvent,
        input: &InputMap,
        time: &Time,
        signals: &mut SignalBus,
    ) {
        let order = self.get_tree_order();
        for id in order {
            let is_active = self.nodes.get(&id).map(|n| n.is_active).unwrap_or(false);
            if is_active {
                let node_rc = self.nodes.get(&id).unwrap().node.clone();
                let mut ctx = NodeContext {
                    current_id: id,
                    tree: self,
                    input,
                    time,
                    signals,
                };
                node_rc.borrow_mut().input(&mut ctx, event);
            }
        }
    }

    pub fn remove_node(&mut self, id: NodeId) {
        self.remove_node_recursive(id);
    }

    pub fn set_node_name(&mut self, id: NodeId, new_name: &str) {
        if let Some(entry) = self.nodes.get_mut(&id) {
            entry.name = new_name.to_string();
            entry.node.borrow_mut().set_name(new_name);
        }
    }

    pub fn flush_deferred(&mut self) {
        if self.pending_free.is_empty() {
            return;
        }

        let to_remove = std::mem::take(&mut self.pending_free);
        for id in to_remove {
            self.remove_node_recursive(id);
        }
    }

    fn remove_node_recursive(&mut self, id: NodeId) {
        if let Some(entry) = self.nodes.remove(&id) {
            // Remove from parent's children list
            if let Some(parent_id) = entry.parent {
                if let Some(parent) = self.nodes.get_mut(&parent_id) {
                    parent.children.retain(|&c| c != id);
                }
            }

            if self.root == Some(id) {
                self.root = None;
            }

            // Remove all children
            for child in entry.children {
                self.remove_node_recursive(child);
            }
        }
    }
}
